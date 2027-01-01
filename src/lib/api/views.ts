/**
 * What the iPhone app's screens show (docs/adr/0017), worked out from the
 * Ledger by the same model code the web's screens and the Agents' tools use:
 * the phone does no budget maths of its own. Money is cents. Pure.
 */
import type { Book } from '@/lib/model/book'
import type { Selection } from '@/lib/model/breakdown'
import type { CategoryMonth, MonthView } from '@/lib/model/month'
import type { Lens } from '@/lib/model/lens'
import type { LedgerIndex } from '@/lib/model/ledger'
import type { Occurrence } from '@/lib/model/plans'
import type { Suggester } from '@/lib/model/suggest'
import type { Txn } from '@/lib/model/types'
import { MIX_COLORS, MIX_REST } from '@/lib/format'
import { breakdown } from '@/lib/model/breakdown'
import {
  ANY_SOURCE,
  categoryOf,
  everyTxn,
  indexLedger,
  ownerOf,
  ruleFor,
  ruleKey,
  storeCategory,
  tagOf,
} from '@/lib/model/ledger'
import {
  describe,
  filterLabel,
  filtersOf,
  isEmpty,
  matchLens,
  parseQuery,
  vocabulary,
  withFilter,
} from '@/lib/model/lens'
import { dollars } from '@/lib/model/money'
import { monthFlow } from '@/lib/model/flow'
import { monthView, upcoming } from '@/lib/model/month'
import { monthPace, spendLevels } from '@/lib/model/pace'
import { paydays } from '@/lib/model/pay'
import { everydayRings } from '@/lib/model/rings'
import { monthBills, monthPay } from '@/lib/model/bills'
import { coverageGaps } from '@/lib/model/coverage'
import { pickableCategoryNames } from '@/lib/model/categories'
import { ruleUses, suggestRules } from '@/lib/model/rules'
import { suggester } from '@/lib/model/suggest'
import { UNCATEGORIZED, unsortedStores } from '@/lib/model/sorting'
import {
  addDays,
  horizon,
  lastDayOf,
  monthLabel,
  monthRange,
  shiftMonth,
} from '@/lib/model/dates'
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
  /** What it's made of, biggest first, each with its purchases' ids. */
  stores: storesOf(r.txns),
})

function storesOf(txns: Array<Txn>) {
  const by = new Map<string, { amount: number; ids: Array<string> }>()
  for (const t of txns) {
    const s = by.get(t.store) ?? { amount: 0, ids: [] }
    s.amount += t.amount
    s.ids.push(t.id)
    by.set(t.store, s)
  }
  return [...by]
    .map(([store, s]) => ({ store, ...s }))
    .sort((a, b) => b.amount - a.amount || a.store.localeCompare(b.store))
}

/** A month in plain text for a message, as the web's "Copy summary" has it. */
function summaryOf(view: MonthView, of: string | null): string {
  const t = view.totals
  return [
    `${monthLabel(view.month, true)}${of ? ` (${of})` : ''}`,
    `Everyday: ${dollars(t.spent)}${t.target ? ` of ${dollars(t.target)} target` : ''}`,
    `Planned bills: ${dollars(t.plannedPaid)} paid${t.plannedLeft ? `, ${dollars(t.plannedLeft)} to come` : ''}`,
    '',
    'Over target:',
    ...view.everyday.flatMap((r) =>
      r.target !== null && r.spent > r.target
        ? [`- ${r.name}: ${dollars(r.spent)} vs ${dollars(r.target)}`]
        : [],
    ),
    '',
    'Biggest stores:',
    ...view.stores
      .slice(0, 5)
      .map((s) => `- ${s.store}: ${dollars(s.amount)} (${s.txns.length})`),
  ].join('\n')
}

/** Overview: one month, for everyone or through a Lens. */
export function overviewView(
  book: Book,
  input: { month?: string; lens?: Lens; owners: Array<string> },
) {
  const { today } = book
  const thisMonth = today.slice(0, 7)
  const month = input.month ?? thisMonth
  const { ix, occurrences, filtered } = lensScope(book, input.lens ?? {})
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
  const rings = everydayRings(view, MIX_COLORS.length)
  return {
    month,
    today,
    person: input.lens?.people?.length === 1 ? input.lens.people[0]! : null,
    /** To send someone. */
    summary: summaryOf(view, filtered ? describe(input.lens!) : null),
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
      /** What most of the months before had spent by each day. */
      low: pace.usual?.map((u) => u.low) ?? null,
      high: pace.usual?.map((u) => u.high) ?? null,
      /** How many months that's from. */
      months: pace.months,
      target: pace.target,
      overPace: pace.overPace,
      /** Each day's step of shade, 0 to 5. */
      levels: spendLevels(pace.daily),
    },
    /** Where it went: Tags outside, their Categories inside. */
    rings: {
      total: rings.total,
      tags: rings.tags,
      slices: rings.slices.map((r) => ({
        name: r.name,
        tag: r.tag,
        value: r.value,
        color: r.rank === null ? MIX_REST : MIX_COLORS[r.rank]!,
        /** The Categories in it: itself, or the small ones together. */
        holds: r.category ? [r.category.name] : r.folded.map((c) => c.name),
      })),
    },
    flow: monthFlow(view, pay?.amount ?? null, { compact: true }),
    paydays: schedules.flatMap((s) =>
      paydays(s, `${month}-01`, lastDayOf(month)),
    ),
    /** Planned Expenses due in the month, paid or not. */
    due: occurrences
      .filter((o) => o.due.slice(0, 7) === month)
      .map((o) => ({
        plan: o.plan.id,
        name: o.plan.name,
        category: o.plan.category,
        due: o.due,
        amount: o.plan.amount,
        paid: o.paidBy && { amount: o.paidBy.amount, date: o.paidBy.date },
      })),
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

/** As Spending on the web: the last 3, 6 or 12 whole months, or one. */
export const PERIODS = ['month', '3', '6', '12'] as const
const TREND_MONTHS = 6

/**
 * Spending on the iPhone: how much of each Category, Account and month a
 * Lens takes, against the whole and the Targets
 * (src/components/spending/SpendingScreen.tsx).
 */
export function spendingView(
  book: Book,
  input: { lens: Lens; period: (typeof PERIODS)[number]; month?: string },
) {
  const { ix, today, plannedIds } = book
  const { lens, period } = input
  const thisMonth = today.slice(0, 7)
  const month = input.month ?? thisMonth
  // The Lens's own dates, when it has them, decide the months.
  const months =
    lens.from && lens.to
      ? monthRange(lens.to.slice(0, 7), 600).filter(
          (m) => m >= lens.from!.slice(0, 7),
        )
      : period === 'month'
        ? [month]
        : monthRange(shiftMonth(thisMonth, -1), Number(period))
  const selecting = !isEmpty(lens)
  const through = (l: Lens): Selection => ({
    owner: l.people?.length === 1 ? l.people[0] : undefined,
    match: selecting ? (t) => matchLens(ix, t, l, plannedIds) : undefined,
  })
  const b = breakdown(ix, months, through(lens), plannedIds)
  // Without the Lens's dates, so the shape around them shows.
  const trendMonths =
    months.length >= TREND_MONTHS
      ? months
      : monthRange(months.at(-1) ?? thisMonth, TREND_MONTHS).filter(
          (m) => m >= (book.months[0] ?? m),
        )
  const trend = breakdown(
    ix,
    trendMonths,
    through({ ...lens, from: undefined, to: undefined }),
    plannedIds,
  ).months
  const inPeriod = new Set(months)
  const found = ix.ledger.txns.filter((t) => matchLens(ix, t, lens, plannedIds))
  const txns = found.filter((t) => inPeriod.has(t.month))
  return {
    today,
    period,
    months,
    /** Every month there is, for choosing one. */
    every: [...new Set([...book.months, thisMonth])].sort(),
    selecting,
    totals: b.totals,
    /** Purchases in the period, and what they come to. */
    count: txns.length,
    amount: txns.reduce((n, t) => n + t.amount, 0),
    /** How many it finds at other times, when it finds none here. */
    elsewhere: txns.length || lens.from || !selecting ? 0 : found.length,
    categories: b.categories,
    sources: b.sources,
    stores: storesOf(txns)
      .slice(0, 12)
      .map(({ store, amount, ids }) => ({
        store,
        amount,
        purchases: ids.length,
      })),
    trend,
  }
}

/** What someone typed, as filters: "kroger over 50 last month". */
export function filtersView(book: Book, q: string) {
  const { filters, rest } = parseQuery(q, vocabulary(book.ix), book.today)
  return {
    lens: filters.reduce<Lens>((l, f) => withFilter(l, f), {}),
    filters: filters.map((f) => {
      const [kind, value] = filterLabel(f)
      return { kind, value }
    }),
    /** Words that aren't any filter. */
    rest,
  }
}

/**
 * The Stores behind a Category on Plan, biggest first, each to file
 * somewhere else or give its own Tag, and how many purchases were Moved
 * there one at a time.
 */
export function categoryView(book: Book, name: string) {
  const { ix, today } = book
  const last = shiftMonth(today.slice(0, 7), -1)
  const months = monthRange(last, 24).filter(
    (m) => m >= (book.months[0] ?? last),
  )
  const inRange = new Set(months)
  const by = new Map<
    string,
    { store: string; source: string; amount: number; purchases: number }
  >()
  let moved = 0
  for (const t of ix.ledger.txns) {
    if (!inRange.has(t.month)) continue
    if (t.category) {
      if (t.category === name) moved++
      continue
    }
    if (storeCategory(ix, t) !== name) continue
    const key = ruleKey(t.sourceCategory, t.store)
    const s = by.get(key) ?? {
      store: t.store,
      source: t.sourceCategory,
      amount: 0,
      purchases: 0,
    }
    s.amount += t.amount
    s.purchases++
    by.set(key, s)
  }
  return {
    name,
    months: months.length,
    moved,
    stores: [...by.values()]
      .sort((a, b) => b.amount - a.amount || a.store.localeCompare(b.store))
      .map((s) => {
        const at = { sourceCategory: s.source, store: s.store }
        const rule = ruleFor(ix, at)
        return {
          ...s,
          /** This one's own rule, as an edit says it saw it. */
          rule: ix.rules.get(ruleKey(s.source, s.store))?.category ?? null,
          tag: rule?.tag ?? null,
        }
      }),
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
export type SpendingView = ReturnType<typeof spendingView>
export type OverviewView = ReturnType<typeof overviewView>
export type PurchasesView = ReturnType<typeof purchasesView>
export type SortView = ReturnType<typeof sortView>
