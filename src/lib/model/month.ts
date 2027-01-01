/**
 * One month against the Budget: what each Category spent next to its
 * Target, the Planned Expenses due, and the biggest Stores. Set-aside
 * Planned Expenses are kept out of the everyday numbers (docs/adr/0002), so
 * a car insurance bill never reads as a blown Insurance budget; monthly ones
 * count like any purchase.
 */

import { addDays, lastDayOf } from './dates'
import {
  categoryOf,
  categoryTag,
  isHousing,
  ownerOf,
  tagOf,
  targetFor,
} from './ledger'
import { TAGS, TAG_LABELS } from './types'
import { matchWindowDays, plannedTxnIds, setAside } from './plans'
import type { LedgerIndex } from './ledger'
import type { Occurrence } from './plans'
import type { Group, Owner, Tag, Txn } from './types'

export interface CategoryMonth {
  name: string
  tag: Tag
  group: Group
  target: number | null
  /** Everyday spending: everything but set-aside Planned Expense payments. */
  spent: number
  txns: Array<Txn>
  planned: Array<Occurrence>
  plannedPaid: number
  plannedLeft: number
}

/** What one Category spent under one Tag. */
export interface TagPart extends CategoryMonth {
  /** The whole Category, as the Budget has it. */
  of: CategoryMonth
}

export interface StoreMonth {
  store: string
  amount: number
  txns: Array<Txn>
}

export interface MonthView {
  month: string
  everyday: Array<CategoryMonth>
  housing: Array<CategoryMonth>
  /** Everyday by Tag: what anything adding up Need, Nice and Fluff reads. */
  tagged: Array<TagPart>
  totals: {
    target: number
    spent: number
    /** Spent on what isn't a Need: where choices show. */
    flexibleSpent: number
    flexibleTarget: number
    plannedPaid: number
    plannedLeft: number
  }
  stores: Array<StoreMonth>
  /** Share of the month gone, 0–1; 1 for past months. */
  elapsed: number
}

function monthTxns(
  ix: LedgerIndex,
  month: string,
  owner: Owner | null,
): Array<Txn> {
  return ix.ledger.txns
    .filter((t) => t.month === month && (!owner || ownerOf(ix, t) === owner))
    .sort((a, b) => a.date.localeCompare(b.date) || b.amount - a.amount)
}

/**
 * Each Category by its purchases' own Tags (`tagOf`, as the filter has it): a
 * Store Rule can make some of them another Tag than the Category's. One with
 * two or more is a part for each, named apart ("Kids · Fluff").
 */
export function byTag(
  ix: LedgerIndex,
  rows: Array<CategoryMonth>,
): Array<TagPart> {
  return rows.flatMap((of) => {
    const parts = TAGS.map((tag) => ({
      tag,
      txns: of.txns.filter((t) => tagOf(ix, t) === tag),
    })).filter((p) => p.txns.length)
    return parts.map(({ tag, txns }) => ({
      ...of,
      of,
      name:
        tag === of.tag || parts.length === 1
          ? of.name
          : `${of.name} · ${TAG_LABELS[tag]}`,
      tag,
      spent: txns.reduce((n, t) => n + t.amount, 0),
      txns,
    }))
  })
}

export function monthView(
  ix: LedgerIndex,
  month: string,
  today: string,
  owner: Owner | null,
  occurrences: Array<Occurrence>,
): MonthView {
  const plannedIds = plannedTxnIds(occurrences)
  const due = owner
    ? []
    : occurrences.filter((o) => o.due.slice(0, 7) === month && setAside(o.plan))

  const rows = new Map<string, CategoryMonth>()
  const row = (name: string): CategoryMonth => {
    let r = rows.get(name)
    if (!r) {
      r = {
        name,
        tag: categoryTag(ix, name),
        group: isHousing(ix, name) ? 'housing' : 'everyday',
        target: targetFor(ix, name, month),
        spent: 0,
        txns: [],
        planned: [],
        plannedPaid: 0,
        plannedLeft: 0,
      }
      rows.set(name, r)
    }
    return r
  }

  const stores = new Map<string, StoreMonth>()
  for (const t of monthTxns(ix, month, owner)) {
    if (plannedIds.has(t.id)) continue
    const r = row(categoryOf(ix, t))
    r.spent += t.amount
    r.txns.push(t)
    if (r.group === 'everyday') {
      const s = stores.get(t.store) ?? { store: t.store, amount: 0, txns: [] }
      s.amount += t.amount
      s.txns.push(t)
      stores.set(t.store, s)
    }
  }
  for (const o of due) {
    const r = row(o.plan.category)
    r.planned.push(o)
    if (o.paidBy) r.plannedPaid += o.paidBy.amount
    else r.plannedLeft += o.plan.amount
  }
  // Everyday Categories with a Target show even before anything is spent.
  for (const name of ix.targets.keys())
    if (!isHousing(ix, name) && targetFor(ix, name, month) !== null) row(name)

  const all = [...rows.values()]
  const bySize = (a: CategoryMonth, b: CategoryMonth) =>
    b.spent +
      b.plannedPaid +
      b.plannedLeft -
      (a.spent + a.plannedPaid + a.plannedLeft) || a.name.localeCompare(b.name)
  const everyday = all.filter((r) => r.group === 'everyday').sort(bySize)
  const housing = all.filter((r) => r.group === 'housing').sort(bySize)

  const sum = (list: Array<CategoryMonth>, f: (r: CategoryMonth) => number) =>
    list.reduce((n, r) => n + f(r), 0)
  const flexible = everyday.filter((r) => r.tag !== 'need')
  const tagged = byTag(ix, everyday)

  const last = lastDayOf(month)
  const first = `${month}-01`
  const elapsed =
    today > last
      ? 1
      : today < first
        ? 0
        : Number(today.slice(8, 10)) / Number(last.slice(8, 10))

  return {
    month,
    everyday,
    housing,
    tagged,
    totals: {
      target: sum(everyday, (r) => r.target ?? 0),
      spent: sum(everyday, (r) => r.spent),
      flexibleSpent: sum(
        tagged.filter((r) => r.tag !== 'need'),
        (r) => r.spent,
      ),
      flexibleTarget: sum(flexible, (r) => r.target ?? 0),
      plannedPaid: sum(all, (r) => r.plannedPaid),
      plannedLeft: sum(all, (r) => r.plannedLeft),
    },
    stores: [...stores.values()]
      .filter((s) => s.amount > 0)
      .sort((a, b) => b.amount - a.amount),
    elapsed,
  }
}

/**
 * Unpaid Planned Expenses due from a little before `today` (a payment can
 * land late) through `until`: what is coming that hasn't hit yet.
 */
export function upcoming(
  occurrences: Array<Occurrence>,
  today: string,
  until: string,
): Array<Occurrence> {
  return occurrences.filter(
    (o) =>
      !o.paidBy &&
      o.due <= until &&
      o.due >= addDays(today, -matchWindowDays(o.plan)),
  )
}

export interface CategoryHistory {
  /** Everyday spending in each month of the window, oldest first. */
  monthly: Array<number>
  /** The same with Planned Expense payments in. */
  allMonthly: Array<number>
  /**
   * Average over the window's months since the Category's first purchase,
   * leaving out Planned Expense payments: a fair starting Target.
   */
  typical: number
  /** The same average with Planned Expense payments in. */
  withPlanned: number
  /** Months the average covers (fewer when the Category is new). */
  months: number
}

/**
 * Each Category's spending over a window of months. A Category that started
 * partway through is averaged over the months since, so it isn't diluted.
 */
export function categoryHistory(
  ix: LedgerIndex,
  window: Array<string>,
  plannedIds: Set<string>,
  owner: Owner | null = null,
): Map<string, CategoryHistory> {
  const index = new Map(window.map((m, i) => [m, i]))
  const first = new Map<string, string>()
  const out = new Map<string, CategoryHistory>()
  for (const t of ix.ledger.txns) {
    const name = categoryOf(ix, t)
    if ((first.get(name) ?? '9999') > t.month) first.set(name, t.month)
    const i = index.get(t.month)
    if (i === undefined || (owner && ownerOf(ix, t) !== owner)) continue
    let h = out.get(name)
    if (!h) {
      h = {
        monthly: window.map(() => 0),
        allMonthly: window.map(() => 0),
        typical: 0,
        withPlanned: 0,
        months: 0,
      }
      out.set(name, h)
    }
    h.allMonthly[i] += t.amount
    if (!plannedIds.has(t.id)) h.monthly[i] += t.amount
  }
  for (const [name, h] of out) {
    const start = first.get(name) ?? window[0]
    const active = window.filter((m) => m >= start).length || 1
    const sum = (list: Array<number>) => list.reduce((a, b) => a + b, 0)
    h.months = active
    h.typical = Math.round(sum(h.monthly) / active)
    h.withPlanned = Math.round(sum(h.allMonthly) / active)
  }
  return out
}
