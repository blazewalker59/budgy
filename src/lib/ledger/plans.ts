/**
 * Saving a Planned Expense, with the check that nobody else changed it first
 * (docs/adr/0017). Server-only.
 */

import { and, eq } from 'drizzle-orm'
import { ensureCategory, still } from './queries'
import type { Plan } from '@/lib/model/types'
import type { HouseholdDatabase as Database } from '@/lib/households/scope'
import { householdRow, inHousehold } from '@/lib/households/scope'
import { plannedExpenses } from '@/lib/db/schema'
import { ChangedError } from '@/lib/errors'

const columns = {
  id: plannedExpenses.id,
  name: plannedExpenses.name,
  category: plannedExpenses.category,
  store: plannedExpenses.store,
  amount: plannedExpenses.amount,
  cadence: plannedExpenses.cadence,
  anchor: plannedExpenses.anchor,
  active: plannedExpenses.active,
}
const FIELDS = Object.keys(columns) as Array<keyof Plan>

/** Add or change one; `was` is how this person saw it, null for a new one. */
export async function savePlannedExpense(
  db: Database,
  plan: Plan,
  was?: Plan | null,
): Promise<void> {
  await ensureCategory(db, plan.category)
  const { id, ...rest } = plan
  const key = inHousehold(db, plannedExpenses, eq(plannedExpenses.id, id))
  const add = db.insert(plannedExpenses).values(householdRow(db, plan))
  if (was === undefined) {
    await add.onConflictDoUpdate({
      target: [plannedExpenses.householdId, plannedExpenses.id],
      set: rest,
    })
    return
  }
  const saved =
    was === null
      ? await add.onConflictDoNothing().returning({ id: plannedExpenses.id })
      : await db
          .update(plannedExpenses)
          .set(rest)
          .where(
            and(
              key,
              ...FIELDS.map((f) =>
                still(
                  columns[f],
                  typeof was[f] === 'boolean' ? Number(was[f]) : was[f],
                ),
              ),
            ),
          )
          .returning({ id: plannedExpenses.id })
  if (saved.length) return
  const now = await db.select(columns).from(plannedExpenses).where(key).get()
  if (now && FIELDS.every((f) => now[f] === plan[f])) return
  throw new ChangedError(
    now
      ? `Someone else just changed ${now.name}. Your change wasn’t saved.`
      : `Someone else just removed ${plan.name}. Your change wasn’t saved.`,
    now ? now.name : null,
  )
}
