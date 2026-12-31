/**
 * Saving a Store Rule, for the web's server function and the iPhone app's
 * API (docs/adr/0017). Server-only.
 */

import { and, eq, inArray, isNull, sql } from 'drizzle-orm'
import { ensureCategory } from './queries'
import type { StoreRule } from '@/lib/model/types'
import type { HouseholdDatabase as Database } from '@/lib/households/scope'
import { householdRow, inHousehold } from '@/lib/households/scope'
import { storeRules, transactions } from '@/lib/db/schema'
import { ChangedError } from '@/lib/errors'
import { ANY_SOURCE } from '@/lib/model/ledger'

export interface StoreRuleChange {
  sourceCategory: string
  store: string
  category?: string | null
  tag?: StoreRule['tag']
}

/** What undoing the change needs. */
export interface StoreRuleSaved {
  /** The rule's Category before. */
  was: string | null
  /** Moves it made redundant, cleared: all were to its Category. */
  cleared: Array<string>
}

/**
 * Change a Store Rule; a field left out keeps its value, null clears it.
 * With `was` (the Category this person saw the rule give), it's saved only
 * if that's still so.
 */
export async function saveStoreRule(
  db: Database,
  data: StoreRuleChange,
  was?: string | null,
): Promise<StoreRuleSaved> {
  const key = and(
    eq(storeRules.sourceCategory, data.sourceCategory),
    inHousehold(db, storeRules),
    // Stores match in any case (ruleKey), so there's one rule for each.
    sql`lower(${storeRules.store}) = lower(${data.store})`,
  )
  const current = await db.select().from(storeRules).where(key).get()
  const before = current?.category ?? null
  const next = {
    sourceCategory: data.sourceCategory,
    store: current?.store ?? data.store,
    category: data.category === undefined ? before : data.category,
    tag: data.tag === undefined ? (current?.tag ?? null) : data.tag,
  }
  if (next.category === data.sourceCategory) next.category = null
  if (was !== undefined && before !== was && before !== next.category)
    throw new ChangedError(
      before
        ? `Someone else just put everything from ${data.store} in ${before}. Your change wasn’t saved.`
        : `Someone else just changed where ${data.store} goes. Your change wasn’t saved.`,
      before,
    )
  if (next.category) await ensureCategory(db, next.category)
  if (!next.category && !next.tag) {
    await db.delete(storeRules).where(key)
    return { was: before, cleared: [] }
  }
  await db
    .insert(storeRules)
    .values(householdRow(db, next))
    .onConflictDoUpdate({
      target: [
        storeRules.householdId,
        storeRules.sourceCategory,
        storeRules.store,
      ],
      set: { category: next.category, tag: next.tag },
    })
  // A store-wide rule makes Moves of that Store to the same place
  // redundant; Moves elsewhere stay as the exceptions they are. So do Moves
  // of purchases that a rule for their own import Category would take back.
  if (data.sourceCategory !== ANY_SOURCE || !next.category)
    return { was: before, cleared: [] }
  const cleared = await db
    .update(transactions)
    .set({ category: null })
    .where(
      and(
        sql`lower(${transactions.store}) = lower(${data.store})`,
        inHousehold(db, transactions),
        eq(transactions.category, next.category),
        sql`not exists (select 1 from ${storeRules} where ${storeRules.householdId} = ${transactions.householdId} and ${storeRules.sourceCategory} = ${transactions.sourceCategory} and lower(${storeRules.store}) = lower(${transactions.store}))`,
      ),
    )
    .returning({ id: transactions.id })
  return { was: before, cleared: cleared.map((t) => t.id) }
}

/** D1 takes 100 values a statement. */
const AT_ONCE = 80

/** Undoing a rule: the Moves it cleared come back, unless Moved again since. */
export async function restoreMoves(
  db: Database,
  ids: ReadonlyArray<string>,
  category: string,
): Promise<void> {
  for (let i = 0; i < ids.length; i += AT_ONCE)
    await db
      .update(transactions)
      .set({ category })
      .where(
        inHousehold(
          db,
          transactions,
          and(
            inArray(transactions.id, ids.slice(i, i + AT_ONCE)),
            isNull(transactions.category),
          ),
        ),
      )
}
