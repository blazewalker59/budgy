/**
 * Saving and removing what Plan keeps, only while it's still as this person
 * saw it (docs/adr/0017): the iPhone app's side of the web's own saves.
 * Server-only.
 */

import { and, desc, eq } from 'drizzle-orm'
import { deleteAccount, saveAccount } from './accounts'
import {
  createLabel,
  findLabel,
  labelAccounts,
  labelIfOurs,
  updateLabel,
} from './labels'
import { saveBaseline, still } from './queries'
import type { SQL } from 'drizzle-orm'
import type { SQLiteColumn } from 'drizzle-orm/sqlite-core'
import type { MoneyInFiling } from '@/lib/moneyIn/service'
import type {
  Account,
  AccountLabel,
  Balance,
  Category,
  PaySchedule,
  Plan,
  SavedLens,
} from '@/lib/model/types'
import type { HouseholdDatabase as Database } from '@/lib/households/scope'
import { householdRow, inHousehold } from '@/lib/households/scope'
import {
  accountLabels,
  accounts,
  balances,
  bankAccounts,
  categories,
  households,
  moneyIn,
  paySchedules,
  plannedExpenses,
  savedLenses,
} from '@/lib/db/schema'
import { fileMoneyIn } from '@/lib/moneyIn/service'
import { ChangedError, UserError } from '@/lib/errors'
import { cleanOwners, isTimeZone } from '@/lib/households/basics'
import { parseOwners } from '@/lib/households/locale'
import { readLens } from '@/lib/model/lens'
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

const ACCOUNT = {
  owner: accounts.owner,
  kind: accounts.kind,
  institution: accounts.institution,
  closed: accounts.closed,
  securedBy: accounts.securedBy,
  label: accounts.label,
  displayName: accounts.displayName,
}
export type AccountFields = Required<Omit<Account, 'name' | 'sourceName'>>

/** Add (`was` null) or change an Account. */
export async function saveAccountSeen(
  db: Database,
  name: string,
  sent: AccountFields,
  was: AccountFields | null,
): Promise<void> {
  const key = inHousehold(db, accounts, eq(accounts.name, name))
  const at = () => db.select(ACCOUNT).from(accounts).where(key).get()
  const to = {
    ...sent,
    securedBy: sent.kind === 'loan' ? sent.securedBy : null,
    label: sent.label === null ? null : (await findLabel(db, sent.label)).name,
  }
  if (!was) {
    const now = await at()
    if (!now || !same(ACCOUNT, now, to))
      await saveAccount(db, { name, ...to }, true)
    return
  }
  const saved = await db
    .update(accounts)
    .set({ ...to, label: to.label && labelIfOurs(db, to.label) })
    .where(and(key, ...asSeen(ACCOUNT, { ...was })))
    .returning({ name: accounts.name })
  if (saved.length) return
  const now = await at()
  if (!now || !same(ACCOUNT, now, to)) changed(name, now)
}

/**
 * Remove an Account without purchases, if its newest Balance is the one this
 * person saw. One a bank keeps up to date is unlinked on the web first.
 */
export async function removeAccount(
  db: Database,
  name: string,
  was: number | null,
): Promise<void> {
  const linked = await db
    .select({ account: bankAccounts.account })
    .from(bankAccounts)
    .where(inHousehold(db, bankAccounts, eq(bankAccounts.account, name)))
    .get()
  if (linked)
    throw new UserError(`${name} is linked to a bank. Close it instead.`)
  const own = await db
    .select({ amount: balances.amount })
    .from(balances)
    .where(inHousehold(db, balances, eq(balances.account, name)))
    .orderBy(desc(balances.date))
    .limit(1)
  if ((own.at(0)?.amount ?? null) !== was) changed(name, own)
  await deleteAccount(db, name)
}

/** An Account's Balance on a day, or none (`amount` null). */
export async function saveBalanceSeen(
  db: Database,
  {
    account,
    date,
    amount,
  }: Omit<Balance, 'amount'> & { amount: number | null },
  was: number | null,
  recordedBy: string,
): Promise<void> {
  const key = inHousehold(
    db,
    balances,
    and(eq(balances.account, account), eq(balances.date, date)),
  )
  const row = { amount: balances.amount }
  const seen = and(key, still(balances.amount, was))
  if (amount === null) await db.delete(balances).where(seen)
  else if (was !== null)
    await db.update(balances).set({ amount, recordedBy }).where(seen)
  else {
    const there = await db
      .select({ name: accounts.name })
      .from(accounts)
      .where(inHousehold(db, accounts, eq(accounts.name, account)))
      .get()
    if (!there) changed(account, undefined)
    await db
      .insert(balances)
      .values(householdRow(db, { account, date, amount, recordedBy }))
      .onConflictDoNothing()
  }
  const now = (await db.select(row).from(balances).where(key).get())?.amount
  if ((now ?? null) !== amount)
    throw new ChangedError(
      `Someone else just changed ${account}’s balance. Yours wasn’t saved.`,
      now ?? null,
    )
}

/**
 * Add (`was` null), rename or recolour an Account label, and give it to
 * `to`, each Account with what it's shown as.
 */
export async function saveLabelSeen(
  db: Database,
  label: AccountLabel,
  was: AccountLabel | null,
  to: Array<{ name: string; displayName: string | null }>,
): Promise<void> {
  const named = (name: string) =>
    db
      .select({ name: accountLabels.name, color: accountLabels.color })
      .from(accountLabels)
      .where(inHousehold(db, accountLabels, eq(accountLabels.name, name)))
      .get()
  const fields = { name: 0, color: 0 }
  const now = await named(label.name)
  if (!now || !same(fields, now, { ...label })) {
    if (was) {
      const seen = await named(was.name)
      if (!seen || !same(fields, seen, { ...was })) changed(was.name, seen)
      await updateLabel(db, was.name, label)
    } else await createLabel(db, label)
  }
  await labelAccounts(db, label.name, to)
}

/** Where net worth is counted from. */
export async function saveBaselineSeen(
  db: Database,
  date: string | null,
  now: string | null,
  was: string | null,
): Promise<void> {
  if (now !== was && now !== date)
    throw new ChangedError(
      'Someone else just changed where net worth starts. Yours wasn’t saved.',
      now,
    )
  await saveBaseline(db, date)
}

const FILING = {
  use: moneyIn.use,
  category: moneyIn.category,
  offset: moneyIn.offset,
  note: moneyIn.note,
}
export type Filing = Required<Omit<MoneyInFiling, 'id'>>

/** Say what one Money in is, and its note. */
export async function fileMoneyInSeen(
  db: Database,
  id: string,
  filing: Filing,
  was: Filing,
  filedBy: string,
): Promise<void> {
  const now = await db
    .select(FILING)
    .from(moneyIn)
    .where(inHousehold(db, moneyIn, eq(moneyIn.id, id)))
    .get()
  if (now && same(FILING, now, { ...filing })) return
  if (now && !same(FILING, now, { ...was }))
    throw new ChangedError(
      'Someone else just changed this. Your change wasn’t saved.',
      now.category ?? now.use,
    )
  await fileMoneyIn(db, { id, ...filing }, filedBy)
}

export interface HouseholdSetup {
  name: string
  timeZone: string
  /** Everyone but Joint, who is always there. */
  people: Array<string>
}

/** The Household's name, time zone and people, which any Member may change
 * (docs/adr/0013). Checked again as it's written, so of two at once the
 * second is told. */
export async function saveHouseholdSeen(
  db: Database,
  setup: HouseholdSetup,
  was: HouseholdSetup,
): Promise<void> {
  const name = setup.name.trim()
  if (!name || name.length > 60)
    throw new UserError('Name your Household (up to 60 characters)')
  if (!isTimeZone(setup.timeZone))
    throw new UserError('Choose a time zone from the list')
  const key = (s: HouseholdSetup) =>
    JSON.stringify([s.name, s.timeZone, cleanOwners(s.people)])
  const ours = eq(households.id, db.householdId)
  const now = await db.select().from(households).where(ours).get()
  const next = key({ ...setup, name })
  const seen = now && key({ ...now, people: parseOwners(now.owners) })
  if (seen === next) return
  const saved =
    now && seen === key(was)
      ? await db
          .update(households)
          .set({
            name,
            timeZone: setup.timeZone,
            owners: JSON.stringify(cleanOwners(setup.people)),
          })
          .where(
            and(
              ours,
              eq(households.name, now.name),
              eq(households.timeZone, now.timeZone),
              eq(households.owners, now.owners),
            ),
          )
          .returning({ id: households.id })
      : []
  if (!saved.length)
    throw new ChangedError(
      'Someone else just changed the Household. Yours wasn’t saved.',
      null,
    )
}

/**
 * Keep a Lens (`was` null), change one, or forget one (`lens` null). Written
 * only over what was just read, so of two at once the second is told.
 */
export async function saveLensSeen(
  db: Database,
  id: string,
  lens: Omit<SavedLens, 'id'> | null,
  was: Omit<SavedLens, 'id'> | null,
  by: string,
): Promise<void> {
  const key = (l: Omit<SavedLens, 'id'> | null | undefined) =>
    l ? JSON.stringify([l.name, readLens({ ...l.lens })]) : null
  const now = await db
    .select({ name: savedLenses.name, lens: savedLenses.lens })
    .from(savedLenses)
    .where(inHousehold(db, savedLenses, eq(savedLenses.id, id)))
    .get()
  if (key(now) === key(lens)) return
  const told = () => changed(now?.name ?? was?.name ?? 'this', now)
  if (key(now) !== key(was)) return told()
  const unchanged = and(
    eq(savedLenses.id, id),
    now && eq(savedLenses.name, now.name),
    now && eq(savedLenses.lens, now.lens),
  )
  const done = !now
    ? await db
        .insert(savedLenses)
        .values(householdRow(db, { id, ...lens!, createdBy: by }))
        .onConflictDoNothing()
        .returning({ id: savedLenses.id })
    : lens
      ? await db
          .update(savedLenses)
          .set(lens)
          .where(inHousehold(db, savedLenses, unchanged))
          .returning({ id: savedLenses.id })
      : await db
          .delete(savedLenses)
          .where(inHousehold(db, savedLenses, unchanged))
          .returning({ id: savedLenses.id })
  if (!done.length) told()
}
