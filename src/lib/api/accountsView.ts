/**
 * Accounts on the iPhone (docs/adr/0017): what each holds or owes, net worth
 * over time and Money in, as the web's Accounts works them out
 * (src/components/accounts). Money is cents. Pure.
 */
import type { Book } from '@/lib/model/book'
import type { MoneyIn } from '@/lib/model/moneyIn'
import type { Txn } from '@/lib/model/types'
import {
  ACCOUNT_GROUPS,
  activity,
  balanceByMonth,
  equity,
  isDebt,
  latestBalances,
  netWorth,
  ownerNames,
  worthHistory,
  worthParts,
} from '@/lib/model/accounts'
import { accountsOverTime } from '@/lib/model/accountsOverTime'
import { daysBetween, monthRange } from '@/lib/model/dates'
import { possibleDuplicates } from '@/lib/model/duplicates'
import { categoryOf, everyTxn } from '@/lib/model/ledger'
import { moneyInByMonth } from '@/lib/model/moneyIn'

/** A Balance older than this may be out of date, as on the web. */
const STALE_DAYS = 35
/** The newest Balances listed; the months go back to the first. */
const RECENT = 60
const MAX_MONEY_IN = 500
const MAX_DUPLICATES = 100

export function accountsView(
  book: Book,
  moneyIn: Array<MoneyIn>,
  household: Array<string>,
  of: { person?: string; kind?: string } = {},
) {
  const { ix, today } = book
  const all = ix.ledger
  // Only one person's, or one kind: net worth and the rest are theirs, as on
  // the web.
  const kinds = ACCOUNT_GROUPS.find((g) => g.title === of.kind)?.kinds
  const ledger =
    of.person === undefined && of.kind === undefined
      ? all
      : {
          ...all,
          accounts: all.accounts.filter(
            (a) =>
              (of.person === undefined || a.owner === of.person) &&
              (of.kind === undefined || !!kinds?.includes(a.kind)),
          ),
        }
  const latest = latestBalances(ledger.balances)
  const reach = activity(ledger)
  const equities = new Map(equity(ledger).map((e) => [e.property, e]))
  const history = worthHistory(ledger, ledger.baseline, today)
  const time =
    history && history.baseline < today
      ? accountsOverTime(ledger, history.baseline, today)
      : null
  const side = (debt: boolean) =>
    time
      ? time.dates.map((_, i) =>
          time.groups
            .filter((g) => g.debt === debt)
            .reduce((n, g) => n + Math.abs(g.values[i]!), 0),
        )
      : []
  const size = (name: string) => latest.get(name)?.amount ?? 0
  const thisMonth = today.slice(0, 7)
  const starting = new Map<string, number>()
  for (const t of everyTxn(ix))
    if (t.starting) starting.set(t.account, (starting.get(t.account) ?? 0) + 1)
  const copy = (t: Txn) => ({
    id: t.id,
    date: t.date,
    store: t.store,
    category: categoryOf(ix, t),
    from: t.starting ? 'starting' : t.synced ? 'bank' : 'upload',
  })
  const made = (half: 'assets' | 'debts') =>
    worthParts(ledger, half).map(({ title, total, accounts }) => ({
      title,
      total,
      accounts: accounts.map((a) => ({
        name: a.account.name,
        amount: a.amount,
      })),
    }))

  return {
    today,
    worth: netWorth(ledger),
    /** What net worth is counted from; `auto` when nobody chose it. */
    baseline: history && {
      date: history.baseline,
      auto: history.auto,
      change: history.now - history.start,
      late: history.late,
    },
    time: {
      dates: time?.dates ?? [],
      net: time?.net ?? [],
      assets: side(false),
      debts: side(true),
      /** Each kind of Account toward net worth: what's owed is below zero. */
      groups: (time?.groups ?? []).map((g) => ({
        title: g.title,
        debt: g.debt,
        values: g.values,
        accounts: g.accounts.map((l) => ({
          name: l.account.name,
          values: l.values,
        })),
      })),
    },
    /** What each half of net worth is made of, the most first. */
    parts: { assets: made('assets'), debts: made('debts') },
    /** One purchase that looks to be here twice. */
    duplicates: possibleDuplicates(ix)
      .slice(0, MAX_DUPLICATES)
      .map(({ key, stays, goes }) => ({
        key,
        account: stays.account,
        amount: stays.amount,
        stays: copy(stays),
        goes: copy(goes),
      })),
    groups: ACCOUNT_GROUPS.flatMap((g) => {
      const open = ledger.accounts
        .filter((a) => !a.closed && g.kinds.includes(a.kind))
        .sort(
          (a, b) => size(b.name) - size(a.name) || a.name.localeCompare(b.name),
        )
      if (!open.length) return []
      return [
        {
          title: g.title,
          debt: isDebt(open[0]!),
          total: open.reduce((n, a) => n + size(a.name), 0),
          equity: g.kinds.includes('property')
            ? open.reduce((n, a) => n + (equities.get(a.name)?.equity ?? 0), 0)
            : null,
          accounts: open.map((a) => a.name),
        },
      ]
    }),
    closed: ledger.accounts.filter((a) => a.closed).map((a) => a.name),
    accounts: ledger.accounts.map((a) => {
      const own = ledger.balances
        .filter((b) => b.account === a.name)
        .sort((x, y) => y.date.localeCompare(x.date))
      const first = own.at(-1)?.date.slice(0, 7)
      const months = first
        ? monthRange(thisMonth, 600).filter((m) => m >= first)
        : []
      const values = balanceByMonth(own, a.name, months)
      const last = own.at(0)
      const e = equities.get(a.name)
      return {
        name: a.name,
        owner: a.owner,
        kind: a.kind,
        institution: a.institution,
        closed: a.closed,
        securedBy: a.securedBy,
        label: a.label ?? null,
        displayName: a.displayName ?? null,
        debt: isDebt(a),
        balance: last?.amount ?? null,
        asOf: last?.date ?? null,
        stale: !!last && daysBetween(last.date, today) > STALE_DAYS,
        equity: e && e.loans.length ? { owed: e.owed, left: e.equity } : null,
        purchases: reach.get(a.name)?.purchases ?? 0,
        /** From the first bulk import, before its own updates. */
        starting: starting.get(a.name) ?? 0,
        firstPurchase: reach.get(a.name)?.first ?? null,
        lastPurchase: reach.get(a.name)?.last ?? null,
        months: months.flatMap((month, i) =>
          values[i] === null ? [] : [{ month, value: values[i]! }],
        ),
        balances: own
          .slice(0, RECENT)
          .map(({ date, amount }) => ({ date, amount })),
      }
    }),
    owners: ownerNames(all.accounts, household),
    labels: ledger.labels,
    moneyIn: {
      toReview: moneyIn.filter((m) => m.use === 'review').length,
      months: moneyInByMonth(moneyIn),
      /** Newest first; one still to review is never left out. */
      items: moneyIn.filter((m, i) => i < MAX_MONEY_IN || m.use === 'review'),
    },
  }
}

export type AccountsView = ReturnType<typeof accountsView>
