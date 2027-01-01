/**
 * Why a Planned Expense past its due date has no payment, for
 * Bills. `schedule` pairs a due date with a purchase only when its Category and
 * Store are exactly the Plan's, so "no payment" is often a charge that
 * hasn't posted, an Account that's behind, or one filed under another name
 * (./plans). Only what none of those explains is late. Pure.
 */
import { addDays, daysBetween } from './dates'
import { categoryOf, everyTxn } from './ledger'
import { matchWindowDays } from './plans'
import type { Plan, Txn } from './types'
import type { Book } from './book'

/** A card's charge can take this long to post. */
export const POSTING_DAYS = 3

export type Unpaid =
  | { why: 'posting' }
  /** What usually pays it has nothing since before it was due. */
  | { why: 'behind'; account: string; last: string }
  /** A purchase that looks like it, which the Plan doesn't name. */
  | {
      why: 'maybe'
      charge: {
        id: string
        date: string
        store: string
        category: string
        amount: number
      }
    }
  | { why: 'late' }

/** Said of too many bills to tell one from another. */
const COMMON = new Set([
  ...['bill', 'bills', 'house', 'home', 'insurance', 'membership', 'monthly'],
  ...['online', 'payment', 'plan', 'plus', 'premium', 'service', 'services'],
  ...['subscription', 'yearly', 'annual', 'company', 'auto'],
])
const words = (s: string) =>
  new Set(
    s
      .toLowerCase()
      .split(/[^a-z0-9]+/)
      .filter((w) => w.length > 3 && !COMMON.has(w)),
  )
const near = (a: number, b: number, by: number) => Math.abs(a - b) <= b * by

/** Whether `t` could be the bill, paid under another name or Category. */
function looksLike(book: Book, plan: Plan, t: Txn): boolean {
  if (plan.store && t.store.toLowerCase() === plan.store.toLowerCase())
    return t.amount >= plan.amount * 0.4
  const its = words(`${plan.name} ${plan.store ?? ''}`)
  for (const w of words(`${t.store} ${t.description}`))
    if (its.has(w)) return near(t.amount, plan.amount, 0.25)
  return (
    categoryOf(book.ix, t) === plan.category &&
    near(t.amount, plan.amount, 0.02)
  )
}

/** Every purchase that paid some due date. */
export function paidIds(book: Book): Set<string> {
  return new Set(
    book.occurrences.flatMap((o) => (o.paidBy ? [o.paidBy.id] : [])),
  )
}

/** For a due date with no payment: null when it isn't due yet. */
export function unpaid(
  book: Book,
  plan: Plan,
  due: string,
  /** Purchases that paid a due date already (`paidIds`). */
  claimed: ReadonlySet<string>,
): Unpaid | null {
  const { ix, today } = book
  if (due >= today) return null
  const window = matchWindowDays(plan)
  let best: Txn | null = null
  for (const t of everyTxn(ix)) {
    const gap = Math.abs(daysBetween(due, t.date))
    if (t.amount <= 0 || gap > window || claimed.has(t.id)) continue
    if (!looksLike(book, plan, t)) continue
    if (!best || gap < Math.abs(daysBetween(due, best.date))) best = t
  }
  if (best) {
    const { id, date, store, amount } = best
    const category = categoryOf(ix, best)
    return { why: 'maybe', charge: { id, date, store, category, amount } }
  }
  if (due >= addDays(today, -POSTING_DAYS)) return { why: 'posting' }
  const payer = book.occurrences
    .filter((o) => o.plan.id === plan.id && o.paidBy)
    .at(-1)?.paidBy?.account
  let last: Txn | null = null
  for (const t of everyTxn(ix))
    if ((!payer || t.account === payer) && (!last || t.date > last.date))
      last = t
  return last && last.date < due
    ? { why: 'behind', account: last.account, last: last.date }
    : { why: 'late' }
}

/** A due date's key: a Plan can have several open. */
export const dueKey = (o: { plan: { id: string }; due: string }) =>
  `${o.plan.id}|${o.due}`

/**
 * Why each due date gone by is unpaid, while a payment could still match; a
 * one-off's, until it's done.
 */
export function unpaidNow(book: Book): Map<string, Unpaid> {
  const claimed = paidIds(book)
  const out = new Map<string, Unpaid>()
  for (const o of book.occurrences) {
    const open =
      o.plan.cadence === 'once' ||
      o.due >= addDays(book.today, -matchWindowDays(o.plan))
    if (o.paidBy || !open) continue
    const why = unpaid(book, o.plan, o.due, claimed)
    if (why) out.set(dueKey(o), why)
  }
  return out
}
