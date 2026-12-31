/**
 * Reading and changing the Ledger in D1, shared by the app's server
 * functions and the Agents' MCP tools (docs/adr/0004). Server-only.
 */

import { and, eq, sql } from 'drizzle-orm'
import { loadSetup } from './setup'
import type { SQL } from 'drizzle-orm'
import type { SQLiteColumn } from 'drizzle-orm/sqlite-core'
import type { HouseholdDatabase as Database } from '@/lib/households/scope'
import type { Ledger } from '@/lib/model/types'
import { householdRow, inHousehold } from '@/lib/households/scope'
import {
  accountLabels,
  accounts,
  balances,
  budgetTargets,
  categories,
  imports,
  paySchedules,
  plannedExpenses,
  savedLenses,
  settings,
  storeRules,
  transactions,
} from '@/lib/db/schema'
import { ChangedError, UserError } from '@/lib/errors'
import { newCategory } from '@/lib/model/defaults'
import { TRANSFER } from '@/lib/model/ledger'
import { readLens } from '@/lib/model/lens'

/** Every row of the Ledger, as the browser and the tools read it. */
export async function loadLedger(db: Database): Promise<Ledger> {
  const [
    cats,
    accts,
    labels,
    txns,
    pay,
    rules,
    targets,
    plans,
    held,
    lenses,
    kept,
    dismissed,
    baseline,
    setup,
  ] = await Promise.all([
    db.select().from(categories).where(inHousehold(db, categories)),
    db.select().from(accounts).where(inHousehold(db, accounts)),
    db
      .select({ name: accountLabels.name, color: accountLabels.color })
      .from(accountLabels)
      .where(inHousehold(db, accountLabels))
      .orderBy(accountLabels.name),
    db
      .select({
        id: transactions.id,
        date: transactions.date,
        month: transactions.month,
        account: transactions.account,
        description: transactions.description,
        store: transactions.store,
        sourceCategory: transactions.sourceCategory,
        amount: transactions.amount,
        category: transactions.category,
        note: transactions.note,
        starting: sql<number>`${imports.account} is null`,
        synced: sql<number>`${transactions.sourceKey} is not null`,
      })
      .from(transactions)
      .leftJoin(
        imports,
        and(
          eq(imports.id, transactions.importId),
          eq(imports.householdId, transactions.householdId),
        ),
      )
      .where(inHousehold(db, transactions))
      .orderBy(transactions.date),
    db
      .select()
      .from(paySchedules)
      .where(inHousehold(db, paySchedules))
      .orderBy(paySchedules.createdAt),
    db.select().from(storeRules).where(inHousehold(db, storeRules)),
    db.select().from(budgetTargets).where(inHousehold(db, budgetTargets)),
    db
      .select()
      .from(plannedExpenses)
      .where(inHousehold(db, plannedExpenses))
      .orderBy(plannedExpenses.createdAt),
    db
      .select({
        account: balances.account,
        date: balances.date,
        amount: balances.amount,
      })
      .from(balances)
      .where(inHousehold(db, balances))
      .orderBy(balances.date),
    db
      .select({
        id: savedLenses.id,
        name: savedLenses.name,
        lens: savedLenses.lens,
      })
      .from(savedLenses)
      .where(inHousehold(db, savedLenses))
      .orderBy(savedLenses.name),
    loadKept(db),
    loadDismissed(db),
    loadBaseline(db),
    loadSetup(db),
  ])
  return {
    categories: cats.map(({ name, tag, group, hidden }) => ({
      name,
      tag,
      group,
      ...(hidden ? { hidden: true } : {}),
    })),
    accounts: accts.map(
      ({
        name,
        sourceName,
        owner,
        kind,
        institution,
        closed,
        securedBy,
        label,
        displayName,
      }) => ({
        name,
        sourceName,
        owner,
        kind,
        institution,
        closed,
        securedBy,
        label,
        displayName,
      }),
    ),
    labels,
    balances: held,
    lenses: lenses.map((l) => ({
      ...l,
      lens: readLens(l.lens as Record<string, unknown>),
    })),
    txns: txns.map(({ starting, synced, ...t }) => ({
      ...t,
      ...(starting ? { starting: true } : {}),
      ...(synced ? { synced: true } : {}),
    })),
    pay: pay.map(({ id, name, amount, cadence, anchor, secondDay }) => ({
      id,
      name,
      amount,
      cadence,
      anchor,
      secondDay,
    })),
    rules: rules.map(({ householdId: _h, ...rule }) => rule),
    targets: targets.map(({ householdId: _h, ...target }) => target),
    plans: plans.map(
      ({ id, name, category, store, amount, cadence, anchor, active }) => ({
        id,
        name,
        category,
        store,
        amount,
        cadence,
        anchor,
        active,
      }),
    ),
    kept,
    dismissed,
    baseline,
    setup,
  }
}

/** Where the net worth baseline is kept (a YYYY-MM-DD day). */
const BASELINE_KEY = 'worth-baseline'

async function loadBaseline(db: Database): Promise<string | null> {
  const row = await db
    .select({ value: settings.value })
    .from(settings)
    .where(inHousehold(db, settings, eq(settings.key, BASELINE_KEY)))
    .get()
  return row && /^\d{4}-\d{2}-\d{2}$/.test(row.value) ? row.value : null
}

/** A baseline chosen, or null to go back to the automatic one. */
export async function saveBaseline(
  db: Database,
  date: string | null,
): Promise<void> {
  if (date === null) {
    await db
      .delete(settings)
      .where(inHousehold(db, settings, eq(settings.key, BASELINE_KEY)))
    return
  }
  await db
    .insert(settings)
    .values(householdRow(db, { key: BASELINE_KEY, value: date }))
    .onConflictDoUpdate({
      target: [settings.householdId, settings.key],
      set: { value: date },
    })
}

/** Where the possible duplicates a Member kept both of are remembered. */
export const KEPT_KEY = 'kept-duplicates'

export function loadKept(db: Database): Promise<Array<string>> {
  return loadKeys(db, KEPT_KEY)
}

/** Where the rule suggestions a Member dismissed are remembered. */
export const DISMISSED_KEY = 'dismissed-rule-suggestions'

function loadDismissed(db: Database): Promise<Array<string>> {
  return loadKeys(db, DISMISSED_KEY)
}

/** A rule suggestion not wanted: never suggest it again. */
export async function dismissSuggestion(
  db: Database,
  key: string,
): Promise<void> {
  await addKey(db, DISMISSED_KEY, key)
}

export async function loadKeys(
  db: Database,
  name: string,
): Promise<Array<string>> {
  const row = await db
    .select({ value: settings.value })
    .from(settings)
    .where(inHousehold(db, settings, eq(settings.key, name)))
    .get()
  const keys: unknown = row ? JSON.parse(row.value) : []
  return Array.isArray(keys) ? keys.filter((k) => typeof k === 'string') : []
}

/** Remember one more key in a setting's list (once). */
export async function addKey(
  db: Database,
  name: string,
  key: string,
): Promise<void> {
  const keys = await loadKeys(db, name)
  if (keys.includes(key)) return
  const value = JSON.stringify([...keys, key])
  await db
    .insert(settings)
    .values(householdRow(db, { key: name, value }))
    .onConflictDoUpdate({
      target: [settings.householdId, settings.key],
      set: { value },
    })
}

/** A Category named in an edit exists from then on. */
export async function ensureCategory(
  db: Database,
  name: string,
): Promise<void> {
  if (name === TRANSFER) return
  await db
    .insert(categories)
    .values(householdRow(db, newCategory(name)))
    .onConflictDoNothing()
}

/**
 * Move one Transaction to a Category (null: back to its Store's). With `was`
 * (the Move this person saw), it's saved only if that's still what is there.
 */
export async function moveTransaction(
  db: Database,
  id: string,
  category: string | null,
  was?: string | null,
): Promise<void> {
  if (category) await ensureCategory(db, category)
  const saved = await db
    .update(transactions)
    .set({ category })
    .where(
      inHousehold(
        db,
        transactions,
        and(eq(transactions.id, id), still(transactions.category, was)),
      ),
    )
    .returning({ id: transactions.id })
  if (saved.length || was === undefined) return
  const now = (await transactionNow(db, id)).category
  if (now !== category)
    throw new ChangedError(
      now
        ? `Someone else just moved this to ${now}. Your change wasn’t saved.`
        : 'Someone else just undid this purchase’s move. Your change wasn’t saved.',
      now,
    )
}

/** Note one Transaction; `was` as in `moveTransaction`. */
export async function noteTransaction(
  db: Database,
  id: string,
  note: string | null,
  was?: string | null,
): Promise<void> {
  const next = note?.trim() || null
  const saved = await db
    .update(transactions)
    .set({ note: next })
    .where(
      inHousehold(
        db,
        transactions,
        and(eq(transactions.id, id), still(transactions.note, was)),
      ),
    )
    .returning({ id: transactions.id })
  if (saved.length || was === undefined) return
  const now = (await transactionNow(db, id)).note
  if (now !== next)
    throw new ChangedError(
      now
        ? `Someone else just changed this note to “${now}”. Yours wasn’t saved.`
        : 'Someone else just removed this note. Yours wasn’t saved.',
      now,
    )
}

/** Only while the column still holds `was`; anything goes without one. */
export function still(
  column: SQLiteColumn,
  was: string | number | null | undefined,
): SQL | undefined {
  return was === undefined ? undefined : sql`${column} is ${was}`
}

async function transactionNow(db: Database, id: string) {
  const row = await db
    .select({ category: transactions.category, note: transactions.note })
    .from(transactions)
    .where(inHousehold(db, transactions, eq(transactions.id, id)))
    .get()
  if (!row) throw new UserError('That purchase isn’t here any more.')
  return row
}
