/**
 * Bills by how often they're paid, and by date: one grouping for the
 * website and the iPhone, so both say the same. Pure.
 */
import { matchWindowDays, monthlySetAside } from './plans'
import { addDays, addMonths, monthRange, shiftMonth } from './dates'
import { CADENCE_MONTHS } from './types'
import type { Book } from './book'
import type { Cadence, Plan } from './types'

/** The most often first, and one-offs last. */
const ORDER: ReadonlyArray<Cadence> = [
  'monthly',
  'quarterly',
  'semiannual',
  'annual',
  'once',
]
export const CADENCE_NAMES: Record<Cadence, string> = {
  monthly: 'Monthly',
  quarterly: 'Every 3 months',
  semiannual: 'Twice a year',
  annual: 'Yearly',
  once: 'One-off',
}

export interface BillGroup {
  cadence: Cadence
  /** What they come to each time they're all paid. */
  total: number
  /** What that is a month; 0 for one-offs. */
  monthly: number
  /** Plan ids, in the order they fall due in a month or a year; paused last. */
  plans: Array<string>
}

export interface BillGroups {
  /** Every active bill that repeats, a month and a year. */
  monthly: number
  yearly: number
  groups: Array<BillGroup>
  /** One-offs over with, the latest first: in no group and no total. */
  done: Array<string>
}

const aMonth = (p: Plan) =>
  p.cadence === 'monthly' ? p.amount : monthlySetAside(p)
const sum = (plans: Array<Plan>, f: (p: Plan) => number) =>
  plans.reduce((n, p) => n + f(p), 0)

/** The days it falls on, in order: in a month "21", in a year "02-05". */
function days(p: Plan): Array<string> {
  const step = CADENCE_MONTHS[p.cadence]
  if (step === 0) return [p.anchor]
  if (step === 1) return [p.anchor.slice(8)]
  return Array.from({ length: 12 / step }, (_, i) =>
    addMonths(p.anchor, i * step).slice(5),
  ).sort()
}

/** A one-off whose day has gone by: with no payment, it says so. */
export const isPast = (p: Plan, today: string) =>
  p.cadence === 'once' && p.anchor < today

/** Paid, or a Member said it's done (it's paused). */
function isDone(book: Book, p: Plan): boolean {
  return (
    isPast(p, book.today) &&
    (!p.active || book.occurrences.some((o) => o.plan.id === p.id && o.paidBy))
  )
}

export function billGroups(book: Book): BillGroups {
  const over = new Set(
    book.ix.ledger.plans.filter((p) => isDone(book, p)).map((p) => p.id),
  )
  const plans = book.ix.ledger.plans.filter((p) => !over.has(p.id))
  const on = plans.filter((p) => p.active)
  return {
    monthly: sum(on, aMonth),
    yearly: sum(on, (p) => {
      const step = CADENCE_MONTHS[p.cadence]
      return step ? (p.amount * 12) / step : 0
    }),
    groups: ORDER.flatMap((cadence) => {
      const all = plans.filter((p) => p.cadence === cadence)
      if (!all.length) return []
      const active = all.filter((p) => p.active)
      return {
        cadence,
        total: sum(active, (p) => p.amount),
        monthly: sum(active, aMonth),
        plans: all
          .map((p) => ({ p, day: days(p)[0]! }))
          .sort(
            (a, b) =>
              Number(b.p.active) - Number(a.p.active) ||
              a.day.localeCompare(b.day) ||
              a.p.name.localeCompare(b.p.name),
          )
          .map(({ p }) => p.id),
      }
    }),
    done: book.ix.ledger.plans
      .filter((p) => over.has(p.id))
      .sort((a, b) => b.anchor.localeCompare(a.anchor))
      .map((p) => p.id),
  }
}

const MONTHS = 'Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec'.split(' ')
const named = (day: string) =>
  `${MONTHS[Number(day.slice(0, 2)) - 1]} ${Number(day.slice(3))}`

function ordinal(n: number): string {
  const teen = n > 10 && n < 14
  return `${n}${(!teen && ['', 'st', 'nd', 'rd'][n % 10]) || 'th'}`
}

/** When it's paid, as suits how often: "21st", "Feb 5", "Feb 5 · Aug 5". */
export function billWhen(p: Plan, today: string): string {
  const all = days(p)
  if (p.cadence === 'once') {
    const plain =
      p.anchor.slice(0, 4) === today.slice(0, 4) ||
      (p.anchor >= today && p.anchor < addMonths(today, 12))
    return named(p.anchor.slice(5)) + (plain ? '' : ` ’${p.anchor.slice(2, 4)}`)
  }
  if (p.cadence === 'monthly')
    return all[0] === '31' ? 'Last day' : ordinal(Number(all[0]))
  if (p.cadence === 'quarterly')
    return `${all.map((d) => named(d).slice(0, 3)).join(' ')}, ${ordinal(Number(p.anchor.slice(8)))}`
  return all.map(named).join(' · ')
}

export interface BillDate {
  plan: string
  due: string
  /** What was paid, or what it should be. */
  amount: number
  /** The day it was paid, if it was. */
  paid: string | null
}

export interface BillMonth {
  month: string
  /** Of bills paid every month, and of the rest. */
  monthly: number
  rest: number
  bills: Array<BillDate>
}

/**
 * Each due date from this month on, by month. Earlier ones are there too
 * while something in them could still be paid, or is a one-off nobody has
 * said is done, with only those in them.
 */
export function billMonths(book: Book, count = 12): Array<BillMonth> {
  const { today, occurrences } = book
  const first = today.slice(0, 7)
  const months = monthRange(shiftMonth(first, count - 1), count)
  const open = occurrences.filter(
    (o) =>
      o.due < first &&
      !o.paidBy &&
      (o.plan.cadence === 'once' ||
        o.due >= addDays(today, -matchWindowDays(o.plan))),
  )
  const before = [...new Set(open.map((o) => o.due.slice(0, 7)))].sort()
  return [...before, ...months].map((month) => {
    const from = month < first ? open : occurrences
    const mine = from.filter((o) => o.due.startsWith(month))
    const bills = mine.map((o) => ({
      plan: o.plan.id,
      name: o.plan.name,
      often: o.plan.cadence === 'monthly',
      due: o.due,
      amount: o.paidBy?.amount ?? o.plan.amount,
      paid: o.paidBy?.date ?? null,
    }))
    bills.sort(
      (a, b) => a.due.localeCompare(b.due) || a.name.localeCompare(b.name),
    )
    const come = (often: boolean) =>
      bills.filter((b) => b.often === often).reduce((n, b) => n + b.amount, 0)
    return {
      month,
      monthly: come(true),
      rest: come(false),
      bills: bills.map(({ name: _n, often: _o, ...b }) => b),
    }
  })
}
