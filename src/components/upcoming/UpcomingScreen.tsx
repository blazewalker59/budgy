/**
 * Bills, on Plan: what they all come to, the months that are heavy and why,
 * then each bill under how often it's paid, or every due date by month.
 * Tapping one opens a sheet with its payments and settings. Last, bills
 * from history that look like they should be planned.
 */

import { useEffect, useMemo, useState } from 'react'
import { Plus, Sparkles } from 'lucide-react'
import { PlanForm } from './PlanForm'
import { PlanSheet } from './PlanSheet'
import type { Plan } from '@/lib/model/types'
import type { PlanLine } from '@/lib/model/plans'
import type { BillGroup, BillMonth } from '@/lib/model/billGroups'
import type { Unpaid } from '@/lib/model/unpaid'
import { useBook } from '@/lib/ledger/book'
import { newPlanId } from '@/lib/ledger/useLedger'
import {
  CADENCE_NAMES,
  billGroups,
  billMonths,
  billWhen,
  isPast,
} from '@/lib/model/billGroups'
import { suggestPlans } from '@/lib/model/detect'
import { matchWindowDays, planLines } from '@/lib/model/plans'
import { dueKey, unpaidNow } from '@/lib/model/unpaid'
import { addDays, dayLabel, monthLabel, relativeDays } from '@/lib/model/dates'
import { dollars } from '@/lib/model/money'
import { CADENCE_LABELS } from '@/lib/model/types'
import { cn } from '@/lib/utils'
import { BillMark } from '@/components/shared/BillMark'
import { Segmented } from '@/components/shared/Layout'
import { LegendSwatch } from '@/components/charts/ChartCard'
import { BillsChart } from '@/components/charts/lazy'

type Order = 'often' | 'date'
const ORDERS: ReadonlyArray<{ value: Order; label: string }> = [
  { value: 'often', label: 'How often' },
  { value: 'date', label: 'By date' },
]
/** localStorage key for the order last chosen. */
export const ORDER_KEY = 'budgy:bills-order'
/** Months by date before "Show all". */
const NEAR = 3

function useOrder(): [Order, (o: Order) => void] {
  const [order, setOrder] = useState<Order>('often')
  // After mount: the server can't know this device's choice.
  useEffect(() => {
    try {
      if (localStorage.getItem(ORDER_KEY) === 'date') setOrder('date')
    } catch {
      // No storage: the usual order.
    }
  }, [])
  return [
    order,
    (o) => {
      setOrder(o)
      try {
        localStorage.setItem(ORDER_KEY, o)
      } catch {
        // Private browsing: remembered for this visit only.
      }
    },
  ]
}

export function UpcomingScreen() {
  const book = useBook()
  const { plans } = book.ix.ledger
  const thisMonth = book.today.slice(0, 7)
  const all = useMemo(() => billGroups(book), [book])
  const months = useMemo(() => billMonths(book), [book])
  const open = useMemo(() => unpaidNow(book), [book])
  const lines = useMemo(
    () =>
      new Map(
        planLines(plans, book.occurrences, book.today).map((l) => [
          l.plan.id,
          l,
        ]),
      ),
    [plans, book],
  )
  const suggestions = useMemo(() => suggestPlans(book.ix, book.today), [book])
  const [order, setOrder] = useOrder()
  const [adding, setAdding] = useState<Plan | null>(null)
  const [viewing, setViewing] = useState<string | null>(null)
  const viewed = plans.find((p) => p.id === viewing)
  const ahead = months.filter((m) => m.month >= thisMonth)

  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-x-3 gap-y-2">
        <h2 className="text-[13px] text-muted">
          <span className="sr-only">Bills: </span>
          <strong className="text-2xl font-extrabold tracking-tight text-foreground tabular-nums">
            {dollars(all.monthly)}
          </strong>{' '}
          a month · {dollars(all.yearly)} a year
        </h2>
        <div className="flex items-center gap-2">
          {plans.length > 0 && (
            <Segmented
              label="Bills order"
              value={order}
              options={ORDERS}
              onChange={setOrder}
            />
          )}
          <button
            type="button"
            onClick={() =>
              setAdding({
                id: newPlanId(),
                name: '',
                category: 'Insurance',
                store: null,
                amount: 0,
                cadence: 'semiannual',
                anchor: addDays(book.today, 30),
                active: true,
              })
            }
            className="inline-flex min-h-9 shrink-0 items-center gap-1 rounded-full bg-foreground px-3 text-xs font-semibold text-background"
          >
            <Plus size={15} aria-hidden /> Add
          </button>
        </div>
      </div>

      <div className="grid gap-3 lg:grid-cols-2 lg:items-start">
        <div className="min-w-0 space-y-1.5">
          {ahead.some((m) => m.bills.length > 0) && (
            <Ahead months={ahead} plans={plans} />
          )}
          <p className="px-1 text-xs text-muted">
            Monthly bills count toward their Category’s Target. The rest stay
            out of Targets and are budgeted on their due dates.
          </p>
        </div>

        <div className="min-w-0 space-y-3">
          {adding && <PlanForm plan={adding} onDone={() => setAdding(null)} />}
          {order === 'often' ? (
            all.groups.map((g) => (
              <Group
                key={g.cadence}
                group={g}
                lines={lines}
                open={open}
                today={book.today}
                onOpen={setViewing}
              />
            ))
          ) : (
            <ByDate
              months={months}
              plans={plans}
              open={open}
              today={book.today}
              onOpen={setViewing}
            />
          )}
          {all.done.length > 0 && (
            <Done
              plans={all.done.flatMap(
                (id) => plans.find((p) => p.id === id) ?? [],
              )}
              today={book.today}
              onOpen={setViewing}
            />
          )}
          {!plans.length && !adding && (
            <p className="rounded-xl border border-dashed border-border px-3 py-2 text-sm text-muted">
              No planned bills yet. Tap <strong>Add</strong> or pick a
              suggestion below.
            </p>
          )}

          {suggestions.length > 0 && (
            <section>
              <h3 className="flex items-center gap-1.5 text-[11px] font-semibold tracking-wide text-muted uppercase">
                <Sparkles size={14} className="text-planned" aria-hidden />
                Looks like a planned bill
              </h3>
              <p className="mb-1 text-xs text-muted">
                Big charges from the same store every few months.
              </p>
              <ul className="divide-y divide-border overflow-hidden rounded-xl border border-border bg-surface">
                {suggestions.map((s) => (
                  <li
                    key={`${s.category}-${s.store}`}
                    className="flex flex-wrap items-center justify-between gap-2 px-3 py-1.5 text-[13px]"
                  >
                    <div className="min-w-0">
                      <p className="font-semibold">
                        {s.store}{' '}
                        <span className="font-normal text-muted">
                          · {s.category}
                        </span>
                      </p>
                      <p className="text-xs text-muted">
                        {CADENCE_LABELS[s.cadence]}:{' '}
                        {s.charges
                          .slice(-4)
                          .map(
                            (c) =>
                              `${dollars(c.amount)} ${monthLabel(c.month)}`,
                          )
                          .join(', ')}
                        . Next about {dayLabel(s.nextDue)}.
                      </p>
                    </div>
                    <button
                      type="button"
                      onClick={() =>
                        setAdding({
                          id: newPlanId(),
                          name: s.store,
                          category: s.category,
                          store: s.store,
                          amount: s.amount,
                          cadence: s.cadence,
                          anchor: s.nextDue,
                          active: true,
                        })
                      }
                      className="min-h-9 rounded-full border border-border px-3 text-xs font-semibold"
                    >
                      Plan for it
                    </button>
                  </li>
                ))}
              </ul>
            </section>
          )}
        </div>
      </div>
      {viewed && <PlanSheet plan={viewed} onClose={() => setViewing(null)} />}
    </div>
  )
}

/** A list of bills under what they share, and what they come to. */
function Bills({
  title,
  total,
  children,
}: {
  title: string
  total: string
  children: React.ReactNode
}) {
  return (
    <section aria-label={title}>
      <h3 className="mb-1 flex items-baseline justify-between gap-3 px-1 text-[13px]">
        <span className="font-bold">{title}</span>
        <span className="text-xs text-muted tabular-nums">{total}</span>
      </h3>
      <ul className="grid grid-cols-[auto_minmax(0,1fr)_auto] gap-x-3 divide-y divide-border overflow-hidden rounded-xl border border-border bg-surface">
        {children}
      </ul>
    </section>
  )
}

/** One bill on one line: when, what, and how much. */
function BillRow({
  when,
  plan,
  amount,
  unpaid,
  past,
  note,
  quiet,
  onOpen,
}: {
  when: string
  plan: Plan
  amount: number
  unpaid?: Unpaid
  /** Too long ago for a payment to match by itself. */
  past?: boolean
  note?: string
  /** Paid or paused. */
  quiet?: boolean
  onOpen: () => void
}) {
  return (
    <li className="col-span-3 grid grid-cols-subgrid">
      <button
        type="button"
        onClick={onOpen}
        className={cn(
          'col-span-3 grid min-h-11 grid-cols-subgrid items-center px-3 py-1.5 text-left text-[13px] tabular-nums hover:bg-sunken',
          quiet && 'text-muted',
        )}
      >
        <span
          className={cn(
            'text-xs font-semibold whitespace-nowrap',
            !quiet && 'text-planned',
          )}
        >
          {when}
        </span>
        <span className="min-w-0 flex-1 truncate">
          <span className="font-semibold">{plan.name}</span>{' '}
          <BillMark unpaid={unpaid} past={past} />
          {note && <span className="text-xs text-muted">{note}</span>}
        </span>
        <span className="text-right font-semibold">{dollars(amount)}</span>
      </button>
    </li>
  )
}

function Group({
  group,
  lines,
  open,
  today,
  onOpen,
}: {
  group: BillGroup
  lines: Map<string, PlanLine>
  open: Map<string, Unpaid>
  today: string
  onOpen: (id: string) => void
}) {
  const { cadence, total, monthly } = group
  return (
    <Bills
      title={CADENCE_NAMES[cadence]}
      total={
        cadence === 'monthly' || cadence === 'once'
          ? dollars(total)
          : `${dollars(total)} · ${dollars(monthly)} a month`
      }
    >
      {group.plans.map((id) => {
        const line = lines.get(id)
        if (!line) return null
        const { plan, next } = line
        return (
          <BillRow
            key={id}
            when={billWhen(plan, today)}
            plan={plan}
            amount={plan.amount}
            unpaid={open.get(dueKey({ plan, due: next ?? plan.anchor }))}
            past={!next && isPast(plan, today)}
            note={plan.active ? undefined : 'paused'}
            quiet={!plan.active}
            onOpen={() => onOpen(id)}
          />
        )
      })}
    </Bills>
  )
}

/** One-offs over with, out of the way until asked for. */
function Done({
  plans,
  today,
  onOpen,
}: {
  plans: Array<Plan>
  today: string
  onOpen: (id: string) => void
}) {
  const [shown, setShown] = useState(false)
  return (
    <div>
      <button
        type="button"
        aria-expanded={shown}
        onClick={() => setShown(!shown)}
        className="min-h-9 px-1 text-xs font-semibold text-accent"
      >
        {shown ? 'Hide done' : `${plans.length} done`}
      </button>
      {shown && (
        <Bills title="Done" total="">
          {plans.map((plan) => (
            <BillRow
              key={plan.id}
              when={billWhen(plan, today)}
              plan={plan}
              amount={plan.amount}
              note={plan.active ? 'paid' : 'done'}
              quiet
              onOpen={() => onOpen(plan.id)}
            />
          ))}
        </Bills>
      )}
    </div>
  )
}

function ByDate({
  months,
  plans,
  open,
  today,
  onOpen,
}: {
  months: Array<BillMonth>
  plans: Array<Plan>
  open: Map<string, Unpaid>
  today: string
  onOpen: (id: string) => void
}) {
  const [all, setAll] = useState(false)
  return (
    <>
      {(all ? months : months.slice(0, NEAR))
        .filter((m) => m.bills.length > 0)
        .map((m) => (
          <Bills
            key={m.month}
            title={monthLabel(m.month, true)}
            total={dollars(m.monthly + m.rest)}
          >
            {m.bills.map((b) => {
              const plan = plans.find((p) => p.id === b.plan)
              if (!plan) return null
              return (
                <BillRow
                  key={dueKey({ plan, due: b.due })}
                  when={dayLabel(b.due)}
                  plan={plan}
                  amount={b.amount}
                  unpaid={open.get(dueKey({ plan, due: b.due }))}
                  past={b.due < addDays(today, -matchWindowDays(plan))}
                  note={
                    b.paid
                      ? 'paid'
                      : b.due >= today
                        ? relativeDays(today, b.due)
                        : open.has(dueKey({ plan, due: b.due }))
                          ? undefined
                          : 'no payment found'
                  }
                  quiet={b.paid !== null}
                  onOpen={() => onOpen(plan.id)}
                />
              )
            })}
          </Bills>
        ))}
      {months.length > NEAR && (
        <button
          type="button"
          onClick={() => setAll(!all)}
          className="min-h-9 px-1 text-xs font-semibold text-accent"
        >
          {all ? 'Show fewer months' : 'Show the whole year'}
        </button>
      )}
    </>
  )
}

/** The year's chart, over it what the picked month has in it. */
function Ahead({
  months,
  plans,
}: {
  months: Array<BillMonth>
  plans: Array<Plan>
}) {
  const [at, setAt] = useState<string | null>(null)
  const m = months.find((x) => x.month === at) ?? months[0]
  const rest = m.bills.flatMap((b) => {
    const plan = plans.find((p) => p.id === b.plan)
    return plan && plan.cadence !== 'monthly'
      ? [{ key: b.due + plan.id, name: plan.name, amount: b.amount }]
      : []
  })
  return (
    <BillsChart
      months={months}
      picked={m.month}
      onPick={setAt}
      caption={
        <span className="block space-y-0.5" role="status">
          <span className="block text-[13px] text-foreground">
            <strong>{monthLabel(m.month, true)}</strong>{' '}
            {dollars(m.monthly + m.rest)}
          </span>
          <span className="flex flex-wrap gap-x-3 gap-y-0.5">
            {m.monthly > 0 && (
              <Part name="Monthly" amount={m.monthly} color="muted" />
            )}
            {rest.map((r) => (
              <Part
                key={r.key}
                name={r.name}
                amount={r.amount}
                color="planned"
              />
            ))}
          </span>
        </span>
      }
    />
  )
}

function Part({
  name,
  amount,
  color,
}: {
  name: string
  amount: number
  color: 'muted' | 'planned'
}) {
  return (
    <span className="flex items-center gap-1">
      <LegendSwatch color={`var(--color-${color})`} shape="dot" />
      {name}{' '}
      <strong className="text-foreground tabular-nums">
        {dollars(amount)}
      </strong>
    </span>
  )
}
