/**
 * A small word beside a bill past its due date: overdue only when nothing
 * explains the missing payment (src/lib/model/unpaid.ts).
 */

import type { Unpaid } from '@/lib/model/unpaid'

export function BillMark({ unpaid }: { unpaid: Unpaid | undefined }) {
  if (unpaid?.why === 'late')
    return <span className="text-xs font-semibold text-over">overdue</span>
  if (!unpaid) return null
  return (
    <span className="text-xs font-normal text-muted">
      {unpaid.why === 'maybe' ? 'looks paid' : 'due'}
    </span>
  )
}
