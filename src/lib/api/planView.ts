/**
 * Plan on the iPhone (docs/adr/0017): the Budget, its Categories, the
 * Planned Expenses and the Pay Schedules, as the web's Plan works them out
 * (src/components/budget/BudgetScreen.tsx, upcoming/UpcomingScreen.tsx).
 * Money is cents. Pure.
 */
import type { Book } from '@/lib/model/book'
import { billGroups, billMonths, billWhen } from '@/lib/model/billGroups'
import { categoryUseCount } from '@/lib/model/categories'
import { coverageGaps } from '@/lib/model/coverage'
import { addDays, monthRange, shiftMonth } from '@/lib/model/dates'
import { suggestPlans } from '@/lib/model/detect'
import { forecast } from '@/lib/model/forecast'
import { categoryTag, targetFor } from '@/lib/model/ledger'
import { budgetMix } from '@/lib/model/mix'
import { categoryHistory } from '@/lib/model/month'
import { incomeSplit, payByMonth, takeHome } from '@/lib/model/pay'
import {
  matchWindowDays,
  monthlySetAside,
  planLines,
  setAside,
} from '@/lib/model/plans'
import { paidIds, unpaid } from '@/lib/model/unpaid'

/** What a typical month averages over; the phone switches between them. */
const SPANS = [3, 6, 12]
/** As far back as a Category's and the pay's months go. */
const MAX_MONTHS = 24

/** `person`: only their spending, against everyone's Targets. */
export function planView(book: Book, person: string | null = null) {
  const { ix, today, plannedIds } = book
  const { ledger } = ix
  const thisMonth = today.slice(0, 7)
  const last = shiftMonth(thisMonth, -1)
  const first = book.months[0] ?? last
  const months = monthRange(last, MAX_MONTHS).filter((m) => m >= first)
  const history = categoryHistory(ix, months, plannedIds, person)
  const typicals = SPANS.map((n) =>
    categoryHistory(ix, monthRange(last, n), plannedIds, person),
  )
  const typical = (name: string, span: number) =>
    typicals[span]!.get(name)?.typical ?? 0
  const target = (name: string) => targetFor(ix, name, thisMonth)
  const group = (name: string) => ix.categories.get(name)?.group ?? 'everyday'

  const names = [
    ...new Set([
      ...ix.categories.keys(),
      ...typicals.flatMap((t) => [...t.keys()]),
    ]),
  ]
  // As on the web, a hidden Category counts while it's spent in or targeted.
  const counted = (span: number) =>
    names.filter(
      (n) =>
        !ix.categories.get(n)?.hidden ||
        typical(n, span) !== 0 ||
        target(n) !== null,
    )
  const sum = (list: Array<string>, f: (n: string) => number) =>
    list.reduce((n, name) => n + f(name), 0)
  const aside = ledger.plans
    .filter((p) => p.active)
    .reduce((n, p) => n + monthlySetAside(p), 0)
  const pay = takeHome(ledger.pay, today)
  const paid = payByMonth(ledger.pay, months)
  const spent = new Map<string, number>()
  for (const t of ledger.txns)
    spent.set(t.month, (spent.get(t.month) ?? 0) + t.amount)

  const claimed = paidIds(book)

  return {
    today,
    month: thisMonth,
    /** The months each Category's figures are for, oldest first. */
    months,
    setAside: aside,
    targets: sum(
      names.filter((n) => group(n) === 'everyday'),
      (n) => target(n) ?? 0,
    ),
    spans: SPANS.map((n, span) => {
      const all = counted(span)
      const everyday = all.filter((c) => group(c) === 'everyday')
      const housing = all.filter((c) => group(c) === 'housing')
      // Against take-home, a Category without a Target counts at its typical.
      const planned = (c: string) => target(c) ?? typical(c, span)
      return {
        months: n,
        typical: sum(everyday, (c) => typical(c, span)),
        /** Shares of take-home pay: a typical month's, and the Budget's. */
        spends: incomeSplit(pay.monthly, {
          everyday: sum(everyday, (c) => typical(c, span)),
          housing: sum(housing, (c) => typical(c, span)),
          planned: aside,
        }),
        budget: incomeSplit(pay.monthly, {
          everyday: sum(everyday, planned),
          housing: sum(housing, planned),
          planned: aside,
        }),
        mix: budgetMix(
          everyday.map((name) => ({
            name,
            typical: typical(name, span),
            target: target(name) ?? 0,
          })),
        ),
        /** Months that may read low: an Account's purchases stop early. */
        low: monthRange(last, n).filter(
          (m) => coverageGaps(ix, m, today).length,
        ),
      }
    }),
    categories: names
      .map((name) => ({
        name,
        tag: categoryTag(ix, name),
        housing: group(name) === 'housing',
        hidden: ix.categories.get(name)?.hidden === true,
        target: target(name),
        /** For each of `spans`. */
        typical: SPANS.map((_, span) => typical(name, span)),
        everyday: history.get(name)?.monthly ?? months.map(() => 0),
        /** With Planned Expense payments in. */
        all: history.get(name)?.allMonthly ?? months.map(() => 0),
        /** Every Target it's had and will have, oldest first. */
        targets: (ix.targets.get(name) ?? [])
          .map(({ startsMonth, amount }) => ({ startsMonth, amount }))
          .sort((a, b) => a.startsMonth.localeCompare(b.startsMonth)),
        unused: categoryUseCount(ledger, name) === 0,
      }))
      .sort(
        (a, b) => b.typical[0]! - a.typical[0]! || a.name.localeCompare(b.name),
      ),
    bills: planLines(ledger.plans, book.occurrences, today).map((l) => ({
      plan: l.plan,
      status: l.status,
      next: l.next,
      more: l.more,
      /** "21st", "Feb 5 · Aug 5". */
      when: billWhen(l.plan, today),
      /** Past due with no payment: why, as far as can be told. A one-off's for good. */
      unpaid: l.next
        ? unpaid(book, l.plan, l.next, claimed)
        : l.plan.active && l.plan.cadence === 'once' && !l.lastPaid
          ? unpaid(book, l.plan, l.plan.anchor, claimed)
          : null,
      /** Each month's share, when it's kept out of Targets. */
      monthly: monthlySetAside(l.plan),
      inTarget: !setAside(l.plan),
      paid: book.occurrences
        .filter((o) => o.plan.id === l.plan.id && (o.due <= today || o.paidBy))
        .reverse()
        .slice(0, MAX_MONTHS)
        .map((o) => ({
          due: o.due,
          amount: o.paidBy?.amount ?? null,
          date: o.paidBy?.date ?? null,
          /** Not paid, but it still could be. */
          waiting:
            !o.paidBy && o.due >= addDays(today, -matchWindowDays(o.plan)),
        })),
    })),
    /** Bills by how often they're paid, as the web groups them. */
    byCadence: billGroups(ledger.plans),
    /** Every due date of the next 12 months, paid ones too. */
    byMonth: billMonths(book),
    forecast: forecast(ix, thisMonth, 12, book.occurrences).map((m) => ({
      month: m.month,
      everyday: m.everyday,
      housing: m.housing,
      planned: m.planned,
      bills: m.occurrences.map((o) => ({
        name: o.plan.name,
        due: o.due,
        amount: o.paidBy ? o.paidBy.amount : o.plan.amount,
        paid: o.paidBy !== null,
      })),
    })),
    suggestions: suggestPlans(ix, today).map(({ charges, ...s }) => ({
      ...s,
      charges: charges.slice(-4).map(({ date, amount }) => ({ date, amount })),
    })),
    pay: {
      monthly: pay.monthly,
      schedules: pay.schedules,
      months: months.map((month, i) => ({
        month,
        received: paid[i]!,
        spent: spent.get(month) ?? 0,
        left: paid[i]! - (spent.get(month) ?? 0),
      })),
    },
  }
}

export type PlanView = ReturnType<typeof planView>
