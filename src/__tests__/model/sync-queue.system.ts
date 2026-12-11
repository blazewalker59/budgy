/**
 * The SimpleFIN sync queue (docs/adr/0012) on tear's Cloudflare host: the
 * production consumer (worker.ts) over D1 and the `budgy-sync` queue, with
 * SimpleFIN Bridge as the fake `simplefin` service.
 *
 * Each step enqueues the connection's sync as the cron does, redelivers the
 * last acknowledged message (queues deliver at least once), answers an open
 * Bridge request (an export from a small pool of overlapping transactions,
 * a 500, or a cut connection), or moves the clock to a retry. Two syncs of
 * the connection may be in flight at once, as `max_concurrency: 2` allows.
 *
 * Pass 1 checks `no-double-import`: each bank transaction is stored once
 * per Account, however its windows overlap and its messages repeat.
 *
 *   tear test src/__tests__/model/sync-queue.system.ts --runs 100 --schedule random --twice
 */
import { cloudflare } from '@anomaly/tear-cloudflare'
import { assert, choice, reply, test } from '@anomaly/tear/mbt'
import type { Choice, World } from '@anomaly/tear/mbt'

const QUEUE = 'budgy-sync'
const MESSAGE = { householdId: 'h', connectionId: 'c1' }
/** The trial's clock starts at 2026-01-01T00:00:00Z. */
const START = Date.UTC(2026, 0, 1) / 1000
const DAY = 86_400

/** Bridge's account ids: a card, a checking account, and one not linked. */
const ACCOUNTS = ['ACT-1', 'ACT-2', 'ACT-3']
/** Four transactions, each always the same, posted 1 to 4 days before the start. */
const POOL = [1, 2, 3, 4].map((n) => ({
  id: `T${n}`,
  posted: START - n * DAY,
  amount: `-${10 + n}.00`,
  description: `Shop T${n}`,
}))
/** What one export holds: overlapping sets of the pool, and a balance. */
const EXPORTS = [
  { ids: ['T1', 'T2'], balance: '-100.00' },
  { ids: ['T2', 'T3'], balance: '-120.00' },
  { ids: ['T1', 'T2', 'T3', 'T4'], balance: '-150.00' },
]

/** Bridge's answer to an accounts request, within the window it asked for. */
function exportFor(path: string, pick: number) {
  const url = new URL(path, 'http://bridge')
  const start = Number(url.searchParams.get('start-date') ?? 0)
  const end = Number(url.searchParams.get('end-date') ?? Infinity)
  const asked = url.searchParams.getAll('account')
  const { ids, balance } = EXPORTS[pick]
  return {
    errlist: [],
    accounts: (asked.length ? asked : ACCOUNTS).map((id) => ({
      id,
      name: id,
      currency: 'USD',
      balance,
      'balance-date': START,
      transactions: POOL.filter(
        (t) => ids.includes(t.id) && t.posted >= start && t.posted < end,
      ),
    })),
  }
}

const edge = cloudflare({
  wrangler: new URL('./wrangler.tear.toml', import.meta.url),
  main: new URL('./worker.ts', import.meta.url),
  env: ({ urls }) => ({ SIMPLEFIN_URL: urls['simplefin'] ?? '' }),
  observe: (node, cf) => {
    if (node !== 'worker') return {}
    const [{ n }] = cf.d1<{ n: number }>(
      'DB',
      "select count(*) as n from sqlite_master where name = 'transactions'",
    )
    return {
      stored: n
        ? cf.d1<{ account: string; description: string; n: number }>(
            'DB',
            'select account, description, count(*) as n from transactions group by account, description order by 1, 2',
          )
        : [],
    }
  },
})

type Act =
  | { worker: { method: 'POST'; path: '/enqueue'; body: typeof MESSAGE } }
  | { worker: { kind: 'redeliver'; queue: typeof QUEUE } }
  | { simplefin: { call: string; part: unknown } }
  | { env: { kind: 'advance'; by: { ms: number } } }

interface Snap {
  stored: Array<{ account: string; description: string; n: number }>
}
interface State {
  enqueued: number
}

const snap = (w: World<State>) => w.snapshots['worker'] as Snap | undefined

export default test({
  id: 'sync-queue',
  description:
    'the SimpleFIN sync queue: enqueue, redelivery and Bridge replies over D1',
  maxSteps: 10,
  // A sync may still wait on Bridge when the steps run out.
  allowPending: true,
  hosts: { worker: edge },
  links: { worker: ['worker', 'simplefin'] },
  services: ['simplefin'],
  state: (): State => ({ enqueued: 0 }),
  choices(w: World<State>): Array<Choice<Act>> {
    const out: Array<Choice<Act>> = [
      choice<Act>(
        { worker: { method: 'POST', path: '/enqueue', body: MESSAGE } },
        2,
      ),
    ]
    if (w.state.enqueued > 0)
      out.push(choice<Act>({ worker: { kind: 'redeliver', queue: QUEUE } }))
    for (const call of w.calls) {
      if (call.service !== 'simplefin') continue
      EXPORTS.forEach((_, pick) =>
        out.push(
          choice<Act>(
            {
              simplefin: {
                call: call.id,
                part: reply.json(200, exportFor(call.path, pick)),
              },
            },
            2,
          ),
        ),
      )
      out.push(
        choice<Act>({
          simplefin: { call: call.id, part: reply.json(500, {}) },
        }),
      )
      out.push(choice<Act>({ simplefin: { call: call.id, part: reply.cut() } }))
    }
    // The consumer's retry waits 10 minutes, then 20.
    if (!w.calls.length)
      out.push(choice<Act>({ env: { kind: 'advance', by: { ms: 600_000 } } }))
    return out
  },
  act(w: World<State>, action: Act) {
    if ('simplefin' in action)
      w.services['simplefin'].reply(
        action.simplefin.call,
        action.simplefin.part as Parameters<
          (typeof w.services)['simplefin']['reply']
        >[1],
      )
    else if ('env' in action) w.env.advance(action.env.by.ms)
    else {
      if ('path' in action.worker) w.state.enqueued++
      w.hosts['worker'].send(action.worker)
    }
  },
  check(w) {
    for (const row of snap(w as World<State>)?.stored ?? [])
      assert(
        row.n === 1,
        'no-double-import',
        `${row.account} holds "${row.description}" ${row.n} times`,
      )
  },
})
