/**
 * Saving and removing what Plan keeps, only while it's still as this person
 * saw it (docs/adr/0017): the iPhone app's side of the web's own saves.
 * Server-only.
 */

import { and, eq } from 'drizzle-orm'
import { still } from './queries'
import type { SQL } from 'drizzle-orm'
import type { SQLiteColumn } from 'drizzle-orm/sqlite-core'
import type { Category, PaySchedule, Plan } from '@/lib/model/types'
import type { HouseholdDatabase as Database } from '@/lib/households/scope'
import { householdRow, inHousehold } from '@/lib/households/scope'
import { categories, paySchedules, plannedExpenses } from '@/lib/db/schema'
import { ChangedError, UserError } from '@/lib/errors'
import { TRANSFER } from '@/lib/model/ledger'

type Values = Record<string, string | number | boolean | null>

const PAY = {
  name: paySchedules.name,
  amount: paySchedules.amount,
  cadence: paySchedules.cadence,
  anchor: paySchedules.anchor,
  secondDay: paySchedules.secondDay,
}
const PLAN = {
  name: plannedExpenses.name,
  category: plannedExpenses.category,
  store: plannedExpenses.store,
  amount: plannedExpenses.amount,
  cadence: plannedExpenses.cadence,
  anchor: plannedExpenses.anchor,
  active: plannedExpenses.active,
}
const CATEGORY = { tag: categories.tag, group: categories.group }

const asSeen = (columns: Record<string, SQLiteColumn>, was: Values) =>
  Object.entries(columns).map(([f, column]): SQL | undefined => {
    const v = was[f] ?? null
    return still(column, typeof v === 'boolean' ? Number(v) : v)
  })
const same = (fields: object, a: Values, b: Values) =>
  Object.keys(fields).every((f) => a[f] === b[f])

function changed(name: string, now: object | undefined): never {
  throw new ChangedError(
    now
      ? `Someone else just changed ${name}. Your change wasn’t saved.`
      : `Someone else just removed ${name}. Your change wasn’t saved.`,
    now ? name : null,
  )
}

/** Add (`was` null) or change a Pay Schedule. */
export async function savePaySchedule(
  db: Database,
  pay: PaySchedule,
  was: PaySchedule | null,
): Promise<void> {
  const { id, ...rest } = pay
  const key = inHousehold(db, paySchedules, eq(paySchedules.id, id))
  const row = { id: paySchedules.id }
  const saved = was
    ? await db
        .update(paySchedules)
        .set(rest)
        .where(and(key, ...asSeen(PAY, { ...was })))
        .returning(row)
    : await db
        .insert(paySchedules)
        .values(householdRow(db, pay))
        .onConflictDoNothing()
        .returning(row)
  if (saved.length) return
  const now = await db.select(PAY).from(paySchedules).where(key).get()
  if (!now || !same(PAY, now, rest)) changed(pay.name, now)
}

/** Gone already is as good as removed. */
export async function removePaySchedule(
  db: Database,
  was: PaySchedule,
): Promise<void> {
  const key = inHousehold(db, paySchedules, eq(paySchedules.id, was.id))
  await db.delete(paySchedules).where(and(key, ...asSeen(PAY, { ...was })))
  const now = await db.select(PAY).from(paySchedules).where(key).get()
  if (now) changed(was.name, now)
}

export async function removePlannedExpense(
  db: Database,
  was: Plan,
): Promise<void> {
  const key = inHousehold(db, plannedExpenses, eq(plannedExpenses.id, was.id))
  await db.delete(plannedExpenses).where(and(key, ...asSeen(PLAN, { ...was })))
  const now = await db.select(PLAN).from(plannedExpenses).where(key).get()
  if (now) changed(was.name, now)
}

type Kind = Pick<Category, 'tag' | 'group'>

/** Add a Category (`was` null), or change its Tag and group. */
export async function saveCategoryKind(
  db: Database,
  category: Kind & { name: string },
  was: Kind | null,
): Promise<void> {
  const { name, tag, group } = category
  if (name.toLowerCase() === TRANSFER.toLowerCase())
    throw new UserError(`${name} can’t be changed.`)
  const key = inHousehold(db, categories, eq(categories.name, name))
  const row = { name: categories.name }
  let saved: Array<unknown>
  if (was)
    saved = await db
      .update(categories)
      .set({ tag, group })
      .where(and(key, ...asSeen(CATEGORY, { ...was })))
      .returning(row)
  else {
    const all = await db
      .select(row)
      .from(categories)
      .where(inHousehold(db, categories))
    const taken = all.find((c) => c.name.toLowerCase() === name.toLowerCase())
    if (taken && taken.name !== name)
      throw new UserError(`There’s already a category called ${taken.name}.`)
    saved = await db
      .insert(categories)
      .values(householdRow(db, { name, tag, group }))
      .onConflictDoNothing()
      .returning(row)
  }
  if (saved.length) return
  const now = await db.select(CATEGORY).from(categories).where(key).get()
  if (now && same(CATEGORY, now, { tag, group })) return
  if (now && !was)
    throw new UserError(`There’s already a category called ${name}.`)
  changed(name, now)
}
