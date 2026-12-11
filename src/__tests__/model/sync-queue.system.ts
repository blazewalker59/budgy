/**
 * The SimpleFIN sync queue (docs/adr/0012, 0014) on tear's Cloudflare host:
 * the production cron and consumer (worker.ts) over D1 and the `budgy-sync`
 * queue, with SimpleFIN Bridge as the fake `simplefin` service.
 *
 * Each step runs the cron, redelivers the last acknowledged message (queues
 * deliver at least once), answers an open Bridge request, or moves the
 * clock on to the next delayed message: a retry (10, then 20 minutes) or a
 * single-account follow-up (30 minutes, then 2 hours). Bridge answers with an export from a small pool of overlapping
 * transactions (a card on routine syncs, a checking account reading back
 * its history), one that reports an account failed, a bank sign-in needed
 * or leaves an account out, a 402, a 403, a 500, or a cut connection. Two
 * deliveries may be in flight at once, as `max_concurrency: 2` allows.
 *
 * Invariants:
 * - `no-double-import`, `money-in-once`: each bank transaction is stored at
 *   most once per Account, however windows overlap and messages repeat.
 * - `balance-from-bridge`: every synced balance is one Bridge sent, with
 *   what a card owes positive.
 * - `credential-never-plaintext`: the access URL's secret is in no table.
 * - `retry-bounded`: the consumer asks for a retry only below MAX_ATTEMPTS.
 * - `member-problem-not-retried`: a 401/402/403 is acknowledged, not retried.
 * - `unreachable-retried`: Bridge unreachable on the first request is
 *   retried while attempts remain.
 * - `follow-up-rounds`: single-account follow-ups go at most two rounds,
 *   for accounts Bridge failed or left out. (A third round takes longer
 *   than a trial; sync.test.ts pins that the rounds stop.)
 * - `window-at-most-90-days`, `history-at-most-180-days`,
 *   `history-per-account`, `history-newest-first`: every request Bridge
 *   gets is one it allows, and history reads back newest first.
 *
 *   tear test src/__tests__/model/sync-queue.system.ts --runs 100 --schedule random --twice
 */
import { cloudflare } from '@anomaly/tear-cloudflare'
import { assert, choice, reply, test } from '@anomaly/tear/mbt'
import type { Choice, World } from '@anomaly/tear/mbt'

const QUEUE = 'budgy-sync'
/** The trial's clock starts at 2026-01-01T00:00:00Z. */
const START = Date.UTC(2026, 0, 1) / 1000
const DAY = 86_400
const MAX_ATTEMPTS = 3
const SECRET = 'model-secret'

/** Bridge's account ids: the card, the checking account, one not linked. */
const ACCOUNTS = ['ACT-1', 'ACT-2', 'ACT-3']
/** Six transactions, each always the same: recent ones, a deposit, older ones. */
const POOL = [
  { id: 'T1', days: 1, amount: '-11.00' },
  { id: 'T2', days: 2, amount: '-12.00' },
  { id: 'T3', days: 3, amount: '-13.00' },
  { id: 'T4', days: 4, amount: '200.00' },
  { id: 'T5', days: 100, amount: '-15.00' },
  { id: 'T6', days: 150, amount: '-16.00' },
].map((t) => ({
  id: t.id,
  posted: START - t.days * DAY,
  amount: t.amount,
  description: `${t.amount.startsWith('-') ? 'Shop' : 'Payroll'} ${t.id}`,
}))
/** What one export holds: overlapping sets of the pool, and a balance. */
const EXPORTS = [
  { ids: ['T1', 'T2', 'T5'], cents: 10_000 },
  { ids: ['T2', 'T3', 'T4', 'T6'], cents: 12_000 },
  { ids: POOL.map((t) => t.id), cents: 15_000 },
]
type Problem = 'failed' | 'reauth' | 'missing'

/** A Bridge request's window and accounts, from its query. */
function requestOf(path: string) {
  const url = new URL(path, 'http://bridge')
  const end = url.searchParams.get('end-date')
  return {
    start: Number(url.searchParams.get('start-date') ?? 0),
    end: end === null ? null : Number(end),
    accounts: url.searchParams.getAll('account'),
  }
}

/** Bridge's answer to an accounts request, within the window it asked for. */
function exportFor(path: string, pick: number, problem?: Problem) {
  const { start, end, accounts: asked } = requestOf(path)
  const { ids, cents } = EXPORTS[pick]
  return {
    errlist:
      problem === 'failed'
        ? [{ code: 'act.failed', msg: 'Try later', account_id: 'ACT-1' }]
        : problem === 'reauth'
          ? [{ code: 'con.auth', msg: 'Log in again', conn_id: 'CON-1' }]
          : [],
    accounts: (asked.length ? asked : ACCOUNTS)
      .filter((id) => !(problem === 'missing' && id === 'ACT-1'))
      .map((id) => ({
        id,
        name: id,
        conn_id: 'CON-1',
        currency: 'USD',
        balance: `-${cents / 100}.00`,
        'balance-date': START,
        transactions: POOL.filter(
          (t) =>
            ids.includes(t.id) &&
            t.posted >= start &&
            (end === null || t.posted < end),
        ),
      })),
  }
}

interface Delivery {
  body: string
  attempts: number
  outcome: string
  statuses: string
}
interface Snap {
  stored: Array<{ account: string; description: string; n: number }>
  moneyIn: Array<{ account: string; description: string; n: number }>
  balances: Array<{ account: string; amount: number }>
  plaintext: Array<string>
  deliveries: Array<Delivery>
}

const edge = cloudflare({
  wrangler: new URL('./wrangler.tear.toml', import.meta.url),
  main: new URL('./worker.ts', import.meta.url),
  env: ({ urls }) => ({ SIMPLEFIN_URL: urls['simplefin'] ?? '' }),
  observe: (node, cf): Snap | object => {
    if (node !== 'worker') return {}
    const tables = cf
      .d1<{ name: string }>(
        'DB',
        "select name from sqlite_master where type = 'table' and name not like 'sqlite_%' and name not like '\\_cf\\_%' escape '\\'",
      )
      .map((t) => t.name)
    if (!tables.includes('model_deliveries'))
      return {
        stored: [],
        moneyIn: [],
        balances: [],
        plaintext: [],
        deliveries: [],
      }
    const grouped = (table: string) =>
      cf.d1<{ account: string; description: string; n: number }>(
        'DB',
        `select account, description, count(*) as n from ${table} group by account, description order by 1, 2`,
      )
    return {
      stored: grouped('transactions'),
      moneyIn: grouped('money_in'),
      balances: cf.d1<{ account: string; amount: number }>(
        'DB',
        "select account, amount from balances where recorded_by like 'SimpleFIN%'",
      ),
      plaintext: tables.filter((t) =>
        JSON.stringify(cf.d1('DB', `select * from "${t}"`)).includes(SECRET),
      ),
      deliveries: cf.d1<Delivery>(
        'DB',
        'select body, attempts, outcome, statuses from model_deliveries order by seq',
      ),
    }
  },
})

type Act =
  | { worker: { kind: 'scheduled' } }
  | { worker: { kind: 'redeliver'; queue: typeof QUEUE } }
  | {
      simplefin: {
        call: string
        part: unknown
        /** What the reply says, for the checks. */
        cents?: number
        problem?: Problem
        outage?: boolean
      }
    }
  | { env: { kind: 'advance'; by: { ms: number } } }

interface State {
  /** Balances Bridge was sent with, in cents owed. */
  balances: Array<number>
  /** Accounts Bridge failed or left out at least once. */
  failed: Array<string>
  /** Bridge calls already checked, and each account's last history end. */
  seen: Array<string>
  historyEnd: Record<string, number>
  /** Bridge's last answer was a 500 or a cut. */
  outage: boolean
}

const snap = (w: World<State>) => w.snapshots['worker'] as Snap | undefined
const nowSeconds = (w: World<State>) => Number(w.nowNs / 1_000_000_000n)
const utcDayStart = (seconds: number) => seconds - (seconds % DAY)

/**
 * Each Bridge request, checked once, at the step after it shows up (state
 * changes only in `act`).
 */
function checkRequests(w: World<State>) {
  const today = utcDayStart(nowSeconds(w))
  for (const call of w.calls) {
    if (call.service !== 'simplefin' || w.state.seen.includes(call.id)) continue
    w.state.seen.push(call.id)
    const { start, end, accounts } = requestOf(call.path)
    const span = (end ?? nowSeconds(w)) - start
    assert(
      span <= 90 * DAY,
      'window-at-most-90-days',
      `${call.path} spans ${span / DAY} days`,
    )
    assert(
      start >= today - 179 * DAY,
      'history-at-most-180-days',
      `${call.path} starts ${(today - start) / DAY} days back`,
    )
    if (end === null) continue
    assert(
      accounts.length > 0,
      'history-per-account',
      `${call.path} reads history for every account`,
    )
    for (const id of accounts) {
      const last = w.state.historyEnd[id]
      assert(
        last === undefined || end <= last,
        'history-newest-first',
        `${id} read back to ${end} after ${last}`,
      )
      w.state.historyEnd[id] = end
    }
  }
}

export default test({
  id: 'sync-queue',
  description:
    'the SimpleFIN sync queue: cron, redelivery, retries and Bridge replies over D1',
  maxSteps: 12,
  // A sync may still wait on Bridge when the steps run out.
  allowPending: true,
  hosts: { worker: edge },
  links: { worker: ['worker', 'simplefin'] },
  services: ['simplefin'],
  state: (): State => ({
    balances: [],
    failed: [],
    seen: [],
    historyEnd: {},
    outage: false,
  }),
  choices(w: World<State>): Array<Choice<Act>> {
    const out: Array<Choice<Act>> = [
      choice<Act>({ worker: { kind: 'scheduled' } }, 2),
    ]
    if (snap(w)?.deliveries.length)
      out.push(choice<Act>({ worker: { kind: 'redeliver', queue: QUEUE } }))
    for (const call of w.calls) {
      if (call.service !== 'simplefin') continue
      const answer = (
        part: unknown,
        weight: number,
        sent?: { cents?: number; problem?: Problem; outage?: boolean },
      ) =>
        out.push(
          choice<Act>({ simplefin: { call: call.id, part, ...sent } }, weight),
        )
      EXPORTS.forEach((e, pick) =>
        answer(reply.json(200, exportFor(call.path, pick)), 3, {
          cents: e.cents,
        }),
      )
      for (const problem of ['failed', 'reauth', 'missing'] as const)
        answer(reply.json(200, exportFor(call.path, 0, problem)), 1, {
          cents: EXPORTS[0].cents,
          problem,
        })
      for (const status of [402, 403]) answer(reply.json(status, {}), 1)
      // Bridge unreachable; an outage lasts until Bridge answers again, so
      // a message can run out of attempts.
      const down = w.state.outage ? 8 : 2
      answer(reply.json(500, {}), down, { outage: true })
      answer(reply.cut(), down, { outage: true })
    }
    // On to the next delayed message: a retry (10, then 20 minutes) or a
    // single-account follow-up (30 minutes, then 2 hours).
    if (!w.calls.length)
      for (const [minutes, weight] of [
        [10, 3],
        [20, 2],
        [30, 2],
        [120, 1],
      ])
        out.push(
          choice<Act>(
            { env: { kind: 'advance', by: { ms: minutes * 60_000 } } },
            weight,
          ),
        )
    return out
  },
  act(w: World<State>, action: Act) {
    checkRequests(w)
    if ('simplefin' in action) {
      const { cents, problem, outage } = action.simplefin
      w.state.outage = outage === true
      if (cents !== undefined && !w.state.balances.includes(cents))
        w.state.balances.push(cents)
      if (
        (problem === 'failed' || problem === 'missing') &&
        !w.state.failed.includes('ACT-1')
      )
        w.state.failed.push('ACT-1')
      w.services['simplefin'].reply(
        action.simplefin.call,
        action.simplefin.part as Parameters<
          (typeof w.services)['simplefin']['reply']
        >[1],
      )
    } else if ('env' in action) w.env.advance(action.env.by.ms)
    else w.hosts['worker'].send(action.worker)
  },
  check(world) {
    const w = world as World<State>
    const s = snap(w)
    if (!s) return
    for (const row of s.stored)
      assert(
        row.n === 1,
        'no-double-import',
        `${row.account} holds "${row.description}" ${row.n} times`,
      )
    for (const row of s.moneyIn)
      assert(
        row.n === 1,
        'money-in-once',
        `${row.account} holds Money in "${row.description}" ${row.n} times`,
      )
    for (const b of s.balances) {
      // A card's balance is what's owed (positive); a bank's as Bridge says.
      const owed = b.account === 'Card' ? b.amount : -b.amount
      assert(
        w.state.balances.includes(owed),
        'balance-from-bridge',
        `${b.account} recorded ${b.amount}, which Bridge never sent`,
      )
    }
    assert(
      s.plaintext.length === 0,
      'credential-never-plaintext',
      `the access URL is in ${s.plaintext.join(', ')}`,
    )
    for (const d of s.deliveries) {
      const statuses = d.statuses ? d.statuses.split(',') : []
      const body = JSON.parse(d.body) as {
        accountIds?: Array<string>
        round?: number
      }
      // Redelivery (a lost ack) may bring a message back past MAX_ATTEMPTS;
      // the consumer only asks for retries below it.
      assert(
        d.outcome !== 'retry' || d.attempts < MAX_ATTEMPTS,
        'retry-bounded',
        `attempt ${d.attempts} of ${d.body} was ${d.outcome}`,
      )
      if (statuses.some((x) => ['401', '402', '403'].includes(x)))
        assert(
          d.outcome === 'ack',
          'member-problem-not-retried',
          `${d.body} answered ${d.statuses} was ${d.outcome}`,
        )
      const first = statuses.at(0)
      if (
        first !== undefined &&
        (first === 'cut' || first.startsWith('5')) &&
        d.attempts < MAX_ATTEMPTS
      )
        assert(
          d.outcome === 'retry',
          'unreachable-retried',
          `attempt ${d.attempts} of ${d.body}, first answered ${first}, was ${d.outcome}`,
        )
      if (body.round !== undefined)
        assert(
          body.round <= 2 &&
            (body.accountIds ?? []).every((id) => w.state.failed.includes(id)),
          'follow-up-rounds',
          `follow-up ${d.body}`,
        )
    }
  },
})
