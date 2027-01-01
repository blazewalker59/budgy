/**
 * Coming up on Overview: unpaid due dates under the months they fall in,
 * as Plan's Bills has them by date. The "in N days" and amounts line up in
 * columns across every row.
 */

import type { Occurrence } from '@/lib/model/plans'
import type { Unpaid } from '@/lib/model/unpaid'
import { dayLabel, monthLabel, relativeDays } from '@/lib/model/dates'
import { dueKey } from '@/lib/model/unpaid'
import { dollars } from '@/lib/model/money'
import { cn } from '@/lib/utils'
import { BillMark } from '@/components/shared/BillMark'
import { Section } from '@/components/shared/Layout'

export function ComingUp({
  items,
  today,
  open,
}: {
  items: Array<Occurrence>
  today: string
  /** Why those gone by are unpaid (`unpaidNow`). */
  open: Map<string, Unpaid>
}) {
  const months = [...new Set(items.map((o) => o.due.slice(0, 7)))].sort()
  return (
    <Section title="Coming up" hint="next 60 days, unpaid">
      {/* One grid so "in N days" and the amounts line up in every row. */}
      <div className="grid grid-cols-[auto_minmax(0,1fr)_auto_auto] gap-x-3 text-[13px] tabular-nums">
        {months.map((month, i) => {
          const mine = items.filter((o) => o.due.startsWith(month))
          const title = monthLabel(month, true)
          return (
            <section
              key={month}
              aria-label={title}
              className={cn(
                'col-span-4 grid grid-cols-subgrid',
                i > 0 && 'border-t border-border',
              )}
            >
              <h3 className="col-span-4 flex items-baseline justify-between bg-sunken/60 px-3 pt-2 pb-1 text-xs">
                <span className="font-bold text-foreground">{title}</span>
                <span className="text-muted">
                  {dollars(mine.reduce((s, o) => s + o.plan.amount, 0))}
                </span>
              </h3>
              <ul className="col-span-4 grid grid-cols-subgrid divide-y divide-border">
                {mine.map((o) => (
                  <li
                    key={dueKey(o)}
                    className="col-span-4 grid grid-cols-subgrid items-center px-3 py-1.5"
                  >
                    <span className="text-xs font-semibold text-planned">
                      {dayLabel(o.due)}
                    </span>
                    <span className="truncate font-semibold">
                      {o.plan.name}
                    </span>
                    <span className="text-xs text-muted">
                      {o.due >= today ? (
                        relativeDays(today, o.due)
                      ) : (
                        <BillMark unpaid={open.get(dueKey(o))} />
                      )}
                    </span>
                    <span className="text-right font-semibold">
                      {dollars(o.plan.amount)}
                    </span>
                  </li>
                ))}
              </ul>
            </section>
          )
        })}
      </div>
    </Section>
  )
}
