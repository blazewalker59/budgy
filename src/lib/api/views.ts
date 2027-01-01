/**
 * What the iPhone app's screens show (docs/adr/0017), worked out from the
 * Ledger by the same model code the web's screens and the Agents' tools use:
 * the phone does no budget maths of its own. Money is cents. Pure.
 */
import type { Book } from '@/lib/model/book'
import type { CategoryMonth } from '@/lib/model/month'
import type { Lens } from '@/lib/model/lens'
import type { LedgerIndex } from '@/lib/model/ledger'
import type { Occurrence } from '@/lib/model/plans'
import type { Suggester } from '@/lib/model/suggest'
import type { Txn } from '@/lib/model/types'
import {
  ANY_SOURCE,
  categoryOf,
  everyTxn,
  indexLedger,
  ownerOf,
  ruleKey,
  storeCategory,
  tagOf,
} from '@/lib/model/ledger'
import { filterLabel, filtersOf, isEmpty, matchLens } from '@/lib/model/lens'
import { monthView, upcoming } from '@/lib/model/month'
import { monthPace } from '@/lib/model/pace'
import { monthBills, monthPay } from '@/lib/model/bills'
import { coverageGaps } from '@/lib/model/coverage'
import { pickableCategoryNames } from '@/lib/model/categories'
import { ruleUses, suggestRules } from '@/lib/model/rules'
import { suggester } from '@/lib/model/suggest'
import { UNCATEGORIZED, unsortedStores } from '@/lib/model/sorting'
import { addDays, horizon } from '@/lib/model/dates'
import { ownerNames } from '@/lib/model/accounts'

/** The Ledger through a Lens, as Overview reads it: its dates left out. */
export function lensScope(
  book: Book,
  lens: Lens,
): { ix: LedgerIndex; occurrences: Array<Occurrence>; filtered: boolean } {
  const l: Lens = { ...lens, from: undefined, to: undefined }
  if (isEmpty(l))
    return { ix: book.ix, occurrences: book.occurrences, filtered: false }
  const txns = book.ix.ledger.txns.filter((t) =>
    matchLens(book.ix, t, l, book.plannedIds),
  )
  const ids = new Set(txns.map((t) => t.id))
  return {
    ix: indexLedger({ ...book.ix.ledger, txns }),
    // Under a Lens, only the planned bills it caught.
    occurrences: book.occurrences.filter(
      (o) => o.paidBy && ids.has(o.paidBy.id),
    ),
    filtered: true,
  }
}

const categoryRow = (r: CategoryMonth) => ({
  name: r.name,
  tag: r.tag,
  spent: r.spent,
  target: r.target,
  purchases: r.txns.length,
  plannedPaid: r.plannedPaid,
  plannedLeft: r.plannedLeft,
})

/** Overview: one month, for everyone or one person. */
export function overviewView(
  book: Book,
  input: { month?: string; person?: string; owners: Array<string> },
) {
  const { today } = book
  const thisMonth = today.slice(0, 7)
  const month = input.month ?? thisMonth
  const { ix, occurrences, filtered } = lensScope(
    book,
    input.person ? { people: [input.person] } : {},
  )
  const view = monthView(ix, month, today, null, occurrences)
  const pace = monthPace(ix, view, today, occurrences)
  const bills = monthBills(ix, view, today, book.plannedIds, !filtered)
  const { pay: schedules } = book.ix.ledger
  const pay =
    filtered || !schedules.length ? null : monthPay(schedules, month, today)
  const touched = (rows: Array<CategoryMonth>) =>
    filtered ? rows.filter((r) => r.spent !== 0 || r.plannedPaid !== 0) : rows
  const isCurrent = month === thisMonth
  const coming = isCurrent ? bills.expected - bills.paid : 0
  const unsorted = unsortedStores(book.ix)
  return {
    month,
    today,
    person: input.person ?? null,
    people: ownerNames(book.ix.ledger.accounts, input.owners),
    /** Months that can be shown, oldest first. */
    months: [...new Set([...book.months, thisMonth, month])].sort(),
    everyday: {
      spent: view.totals.spent,
      target: view.totals.target,
      /** The Budget's even pace by today. */
      onPace: Math.round(view.totals.target * view.elapsed),
      elapsed: view.elapsed,
    },
    pace: {
      daily: pace.daily,
      total: pace.total,
      today: pace.today,
      usual: pace.usual?.map((u) => u.median) ?? null,
      vsUsual: pace.vsUsual,
    },
    categories: touched(view.everyday).map(categoryRow),
    housing: touched(view.housing).map(categoryRow),
    stores: view.stores.slice(0, 15).map((s) => ({
      store: s.store,
      amount: s.amount,
      purchases: s.txns.length,
    })),
    bills: { paid: bills.paid, expected: bills.expected, lines: bills.lines },
    pay: pay && {
      ...pay,
      /** Take-home less what's gone and what's still coming. */
      left: pay.amount - view.totals.spent - bills.paid - coming,
    },
    comingUp:
      isCurrent && !filtered
        ? upcoming(book.occurrences, today, addDays(today, 60)).map((o) => ({
            plan: o.plan.id,
            name: o.plan.name,
            category: o.plan.category,
            due: o.due,
            amount: o.plan.amount,
            horizon: horizon(today, o.due),
          }))
        : [],
    behind: coverageGaps(book.ix, month, today).map((g) => ({
      account: g.account,
      last: g.last,
    })),
    toSort: {
      stores: unsorted.length,
      purchases: unsorted.reduce((n, s) => n + s.purchases, 0),
      amount: unsorted.reduce((n, s) => n + s.spent, 0),
    },
  }
}

/** How many Categories a purchase offers before "All Categories". */
const OFFERED = 6

export function purchaseRow(book: Book, t: Txn, suggest: Suggester) {
  const { ix } = book
  const category = categoryOf(ix, t)
  return {
    id: t.id,
    date: t.date,
    store: t.store,
    description: t.description,
    account: t.account,
    owner: ownerOf(ix, t),
    category,
    /** Where to Move it, likeliest first; never where it is. */
    suggest: suggest(t)
      .filter((c) => c !== category)
      .slice(0, OFFERED),
    /** Where its Store's go: what undoing a Move returns it to. */
    usual: storeCategory(ix, t),
    /** Its own Move, if any: what an edit says it saw (`was`). */
    move: t.category,
    /** Where its Store always goes, if anywhere: what "Always" says it saw. */
    rule: ix.rules.get(ruleKey(ANY_SOURCE, t.store))?.category ?? null,
    tag: tagOf(ix, t),
    planned: book.plannedIds.has(t.id),
    amount: t.amount,
    note: t.note,
  }
}

/** Newest first, the larger first on the same day: the web's order. */
const newestFirst = (a: Txn, b: Txn) =>
  b.date.localeCompare(a.date) ||
  b.amount - a.amount ||
  a.id.localeCompare(b.id)

/** Purchases through a Lens, a page at a time. */
export function purchasesView(
  book: Book,
  input: { lens: Lens; after?: string; limit: number },
) {
  const found = everyTxn(book.ix)
    .filter((t) => matchLens(book.ix, t, input.lens, book.plannedIds))
    .sort(newestFirst)
  const at = input.after ? found.findIndex((t) => t.id === input.after) + 1 : 0
  const page = found.slice(at, at + input.limit)
  const suggest = suggester(book.ix, book.today)
  return {
    today: book.today,
    count: found.length,
    /** Everything found, Planned bills in; Transfers aren't spending. */
    total: found.reduce(
      (n, t) => (categoryOf(book.ix, t) === 'Transfer' ? n : n + t.amount),
      0,
    ),
    filters: filtersOf(input.lens).map((filter) => {
      const [kind, value] = filterLabel(filter)
      return { filter, kind, value }
    }),
    items: page.map((t) => purchaseRow(book, t, suggest)),
    next: at + page.length < found.length ? (page.at(-1)?.id ?? null) : null,
  }
}

/** How far back a Category's use counts toward its place in the picker. */
const RECENT_DAYS = 120

/** Stores still to sort, and the Categories to offer, most used first. */
export function sortView(book: Book) {
  const { ix, today } = book
  const suggest = suggester(ix, today)
  const since = addDays(today, -RECENT_DAYS)
  const uses = new Map<string, number>()
  const purchases = new Map<string, Array<Txn>>()
  for (const t of ix.ledger.txns) {
    const name = categoryOf(ix, t)
    if (name === UNCATEGORIZED) {
      const key = t.store.toLowerCase()
      purchases.set(key, [...(purchases.get(key) ?? []), t])
    } else if (t.date >= since) uses.set(name, (uses.get(name) ?? 0) + 1)
  }
  return {
    today,
    stores: unsortedStores(ix).map((s) => ({
      ...s,
      suggest: suggest({
        store: s.store,
        amount: Math.round(s.spent / s.purchases),
      }).slice(0, OFFERED),
      recent: (purchases.get(s.store.toLowerCase()) ?? [])
        .sort(newestFirst)
        .slice(0, 3)
        .map((t) => purchaseRow(book, t, suggest)),
    })),
    categories: pickableCategoryNames(ix)
      .filter((n) => n !== UNCATEGORIZED)
      .map((name) => ({
        name,
        tag: ix.categories.get(name)?.tag ?? 'nice',
        housing: ix.categories.get(name)?.group === 'housing',
        uses: uses.get(name) ?? 0,
      }))
      .sort((a, b) => b.uses - a.uses || a.name.localeCompare(b.name)),
  }
}

/** Where Stores always go: every Store Rule, and the ones the Moves suggest. */
export function rulesView({ ix }: Book) {
  return {
    rules: ruleUses(ix).map(({ rule, purchases, last }) => ({
      store: rule.store,
      /** The import Category it's only for; null when it's every purchase. */
      source: rule.sourceCategory === ANY_SOURCE ? null : rule.sourceCategory,
      category: rule.category,
      tag: rule.tag,
      /** What it files now, Moves aside, and the newest of them. */
      purchases,
      last,
    })),
    suggestions: suggestRules(ix),
  }
}

export type RulesView = ReturnType<typeof rulesView>
export type OverviewView = ReturnType<typeof overviewView>
export type PurchasesView = ReturnType<typeof purchasesView>
export type SortView = ReturnType<typeof sortView>
