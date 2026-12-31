/**
 * Setting many Targets at once, from one month on (accepting each Everyday
 * Category's Typical month during setup). Earlier months keep theirs.
 * Server-only.
 */

import { and, eq } from 'drizzle-orm'
import { ensureCategory, still } from './queries'
import type { HouseholdDatabase as Database } from '@/lib/households/scope'
import { householdRow, inHousehold } from '@/lib/households/scope'
import { budgetTargets, categories } from '@/lib/db/schema'
import { newCategory } from '@/lib/model/defaults'
import { TRANSFER } from '@/lib/model/ledger'
import { money } from '@/lib/model/money'
import { ChangedError, UserError } from '@/lib/errors'

/**
 * One Category's Target from a month on; null removes that month's row. With
 * `was` (the row this person saw, null for none), it's saved only if that's
 * still what is there.
 */
export async function saveTarget(
  db: Database,
  data: { category: string; startsMonth: string; amount: number | null },
  was?: number | null,
): Promise<void> {
  const { category, startsMonth, amount } = data
  const key = and(
    eq(budgetTargets.category, category),
    inHousehold(db, budgetTargets),
    eq(budgetTargets.startsMonth, startsMonth),
  )
  const kept = and(key, still(budgetTargets.amount, was))
  const row = { startsMonth: budgetTargets.startsMonth }
  if (amount !== null) await ensureCategory(db, category)
  let saved: Array<unknown>
  if (amount === null)
    saved = await db.delete(budgetTargets).where(kept).returning(row)
  else {
    const add = db
      .insert(budgetTargets)
      .values(householdRow(db, { category, startsMonth, amount }))
    if (was === undefined)
      saved = await add
        .onConflictDoUpdate({
          target: [
            budgetTargets.householdId,
            budgetTargets.category,
            budgetTargets.startsMonth,
          ],
          set: { amount },
        })
        .returning(row)
    else if (was === null)
      saved = await add.onConflictDoNothing().returning(row)
    else
      saved = await db
        .update(budgetTargets)
        .set({ amount })
        .where(kept)
        .returning(row)
  }
  if (saved.length || was === undefined) return
  const now =
    (await db.select().from(budgetTargets).where(key).get())?.amount ?? null
  if (now !== amount)
    throw new ChangedError(
      now === null
        ? `Someone else just removed the Target for ${category}. Your change wasn’t saved.`
        : `Someone else just set ${category} to ${money(now)}. Your change wasn’t saved.`,
      now,
    )
}

export async function saveTargets(
  db: Database,
  startsMonth: string,
  targets: ReadonlyArray<{ category: string; amount: number }>,
): Promise<void> {
  if (!/^\d{4}-\d{2}$/.test(startsMonth)) throw new UserError('Choose a month.')
  if (targets.some((t) => t.category === TRANSFER))
    throw new UserError('Transfers have no Target.')
  const names = new Set(targets.map((t) => t.category))
  if (names.size !== targets.length)
    throw new UserError('Each category once, please.')
  if (!targets.length) return
  const statements = [
    ...[...names].map((name) =>
      db
        .insert(categories)
        .values(householdRow(db, newCategory(name)))
        .onConflictDoNothing(),
    ),
    ...targets.map((t) =>
      db
        .insert(budgetTargets)
        .values(householdRow(db, { ...t, startsMonth }))
        .onConflictDoUpdate({
          target: [
            budgetTargets.householdId,
            budgetTargets.category,
            budgetTargets.startsMonth,
          ],
          set: { amount: t.amount },
        }),
    ),
  ]
  await db.batch(statements as [(typeof statements)[number]])
}
