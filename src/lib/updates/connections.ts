/**
 * SimpleFIN Bridge connections for a Household (docs/adr/0010): connect with
 * a one-time setup token, discover its accounts, and map each one to a Budgy
 * Account. Discovery imports nothing; syncing mapped accounts is sync.ts.
 */
import { and, count, eq, exists, inArray, isNull, sql } from 'drizzle-orm'
import {
  connectionKeyReady,
  currentKey,
  encryptAccess,
  openAccess,
} from './crypto'
import {
  SimplefinError,
  claimSimplefin,
  fetchSimplefin,
} from './simplefinClient'
import type { BankKeys } from './crypto'
import type {
  SimplefinAccount,
  SimplefinIssue,
  SimplefinOptions,
} from './simplefinClient'
import type { HouseholdDatabase } from '@/lib/households/scope'
import type { Account } from '@/lib/model/types'
import type { ConnectionIssue } from '@/lib/db/schema'
import { hashToken } from '@/lib/agents/tokens'
import { accounts, bankAccounts, bankConnections } from '@/lib/db/schema'
import { householdRow, inHousehold } from '@/lib/households/scope'
import { findAccount } from '@/lib/ledger/accounts'
import { householdTimeZone } from '@/lib/households/locale'
import { today } from '@/lib/model/dates'
import { ChangedError, UserError } from '@/lib/errors'

/** One Bridge connection covers many banks; a few is plenty. */
export const MAX_CONNECTIONS = 5
/**
 * Bridge asks clients to stay under 24 requests a day per connection, for
 * all accounts and for single accounts (separate quotas). Budgy counts both
 * kinds together, so neither can pass 20 (docs/adr/0014).
 */
export const DAILY_REQUESTS = 20
/**
 * Requests Budgy makes on its own beyond a routine sync (older history,
 * retrying single accounts) stop with this many left, so the day's
 * scheduled syncs and a Member's Sync now always have room.
 */
export const ROUTINE_RESERVE = 4

/** Today's request allowance is used up; the next run picks up from here. */
export class RequestLimitError extends UserError {
  constructor() {
    super(
      'This connection has reached today’s SimpleFIN request limit. Try again tomorrow.',
    )
  }
}
const NOT_CONFIGURED =
  'Bank connections aren’t set up on this Budgy server yet (BANK_CONNECTION_KEY).'

/** Ciphertext opens only for the Household and connection it was made for. */
const context = (db: HouseholdDatabase, id: string) =>
  `simplefin:${db.householdId}:${id}`

export async function connectSimplefin(
  db: HouseholdDatabase,
  member: { email: string },
  input: { name: string; setupToken: string },
  secret: BankKeys,
  transport: typeof fetch = fetch,
): Promise<{ id: string }> {
  // A setup token works once: don't spend it unless it can be stored.
  if (!connectionKeyReady(currentKey(secret)))
    throw new UserError(NOT_CONFIGURED)
  const [{ connected }] = await db
    .select({ connected: count() })
    .from(bankConnections)
    .where(inHousehold(db, bankConnections))
  if (connected >= MAX_CONNECTIONS)
    throw new UserError(
      `A Household can have ${MAX_CONNECTIONS} bank connections. Disconnect one you no longer use.`,
    )
  const access = await claimSimplefin(input.setupToken, transport)
  const accessHash = await hashToken(access)
  const taken = await db
    .select({ id: bankConnections.id })
    .from(bankConnections)
    .where(eq(bankConnections.accessHash, accessHash))
    .get()
  if (taken) throw new UserError('This SimpleFIN access is already connected.')
  const id = crypto.randomUUID()
  await db.insert(bankConnections).values(
    householdRow(db, {
      id,
      name: input.name,
      createdBy: member.email,
      encryptedAccess: await encryptAccess(
        access,
        currentKey(secret),
        context(db, id),
      ),
      accessHash,
      status: 'ready' as const,
    }),
  )
  try {
    await discoverAccounts(db, id, secret, transport)
  } catch {
    // Saved as needing attention; the Member can retry discovery.
  }
  return { id }
}

/**
 * Give an existing connection a new setup token, when Bridge stopped
 * accepting its access (revoked, or its credentials changed). Its links,
 * history and sync state stay: Bridge account ids belong to the Member's
 * Bridge account, not the token, so they match again. An account that
 * doesn't come back shows as no longer shared, still linked.
 */
export async function reconnectSimplefin(
  db: HouseholdDatabase,
  input: { id: string; setupToken: string },
  secret: BankKeys,
  transport: typeof fetch = fetch,
): Promise<void> {
  if (!connectionKeyReady(currentKey(secret)))
    throw new UserError(NOT_CONFIGURED)
  // Before the token is spent: it must be this Household's connection.
  const connection = await db
    .select({ id: bankConnections.id })
    .from(bankConnections)
    .where(inHousehold(db, bankConnections, eq(bankConnections.id, input.id)))
    .get()
  if (!connection) throw new UserError('That bank connection no longer exists.')
  const access = await claimSimplefin(input.setupToken, transport)
  const accessHash = await hashToken(access)
  const taken = await db
    .select({ id: bankConnections.id })
    .from(bankConnections)
    .where(eq(bankConnections.accessHash, accessHash))
    .get()
  if (taken && taken.id !== input.id)
    throw new UserError('This SimpleFIN access is already connected.')
  await db
    .update(bankConnections)
    .set({
      encryptedAccess: await encryptAccess(
        access,
        currentKey(secret),
        context(db, input.id),
      ),
      accessHash,
      status: 'ready',
      lastError: null,
      issues: null,
    })
    .where(inHousehold(db, bankConnections, eq(bankConnections.id, input.id)))
  try {
    await discoverAccounts(db, input.id, secret, transport)
  } catch {
    // Saved as needing attention; the Member can refresh it.
  }
}

/** Count a Bridge request against today's allowance, or refuse it. */
async function spendRequest(db: HouseholdDatabase, id: string, reserve = 0) {
  const day = today(await householdTimeZone(db))
  const spent = await db
    .update(bankConnections)
    .set({
      requestDay: day,
      requestCount: sql`case when ${bankConnections.requestDay} = ${day} then ${bankConnections.requestCount} + 1 else 1 end`,
    })
    .where(
      inHousehold(
        db,
        bankConnections,
        and(
          eq(bankConnections.id, id),
          sql`(${bankConnections.requestDay} is not ${day} or ${bankConnections.requestCount} < ${DAILY_REQUESTS - reserve})`,
        ),
      ),
    )
    .returning({ id: bankConnections.id })
  if (!spent.length) throw new RequestLimitError()
}

/** Refresh the list of accounts Bridge shares, with no transactions. */
export async function discoverAccounts(
  db: HouseholdDatabase,
  id: string,
  secret: BankKeys,
  transport: typeof fetch = fetch,
): Promise<void> {
  await readBridge(db, id, secret, { balancesOnly: true }, transport)
}

/**
 * One request to Bridge for a connection, within its daily allowance (less
 * `reserve`, for requests Budgy makes on its own). What it lists refreshes
 * the discovered accounts; a failure marks the connection as needing
 * attention, with a safe message.
 */
export async function readBridge(
  db: HouseholdDatabase,
  id: string,
  secret: BankKeys,
  options: SimplefinOptions & { reserve?: number },
  transport: typeof fetch = fetch,
): Promise<{
  accounts: Array<SimplefinAccount>
  issues: Array<SimplefinIssue>
}> {
  const connection = await db
    .select()
    .from(bankConnections)
    .where(inHousehold(db, bankConnections, eq(bankConnections.id, id)))
    .get()
  if (!connection) throw new UserError('That bank connection no longer exists.')
  if (!connectionKeyReady(currentKey(secret)))
    throw new UserError(NOT_CONFIGURED)
  const { reserve, ...request } = options
  await spendRequest(db, id, reserve)
  let found: Awaited<ReturnType<typeof fetchSimplefin>>
  try {
    const { access, resealed } = await openAccess(
      connection.encryptedAccess,
      secret,
      context(db, id),
    )
    // Opened with the previous key during a rotation: store it under the
    // current one, so the previous key can be retired.
    if (resealed)
      await db
        .update(bankConnections)
        .set({ encryptedAccess: resealed })
        .where(inHousehold(db, bankConnections, eq(bankConnections.id, id)))
    found = await fetchSimplefin(access, request, transport)
  } catch (error) {
    const message =
      error instanceof SimplefinError
        ? error.message
        : 'This connection’s credentials couldn’t be opened. Make a new setup token in SimpleFIN Bridge and reconnect.'
    // The credential is kept, so the Member sees what's wrong and can
    // reconnect it with a new setup token.
    const status =
      error instanceof SimplefinError && error.kind === 'payment'
        ? ('payment_required' as const)
        : error instanceof SimplefinError && error.kind === 'auth'
          ? ('revoked' as const)
          : ('attention' as const)
    await db
      .update(bankConnections)
      .set({ status, lastError: message, issues: null })
      .where(inHousehold(db, bankConnections, eq(bankConnections.id, id)))
    throw error instanceof SimplefinError ? error : new UserError(message)
  }
  const statements = found.accounts.map((a) =>
    db
      .insert(bankAccounts)
      .values(
        householdRow(db, {
          connectionId: id,
          providerId: a.id,
          name: a.name,
          institution: a.institution,
          currency: a.currency,
          present: true,
          connId: a.connId,
        }),
      )
      .onConflictDoUpdate({
        target: [
          bankAccounts.householdId,
          bankAccounts.connectionId,
          bankAccounts.providerId,
        ],
        set: {
          name: a.name,
          institution: a.institution,
          currency: a.currency,
          present: true,
          connId: a.connId,
        },
      }),
  )
  // Everything is absent until Bridge lists it again; mappings are kept. A
  // request for some accounts says nothing about the others.
  await db.batch([
    db
      .update(bankAccounts)
      .set({ present: false })
      .where(
        inHousehold(
          db,
          bankAccounts,
          and(
            eq(bankAccounts.connectionId, id),
            request.accounts
              ? inArray(bankAccounts.providerId, [...request.accounts])
              : undefined,
          ),
        ),
      ),
    ...statements,
    db
      .update(bankConnections)
      .set({
        status: found.problems.length ? 'attention' : 'ready',
        issues: found.issues.length ? connectionIssues(found.issues) : null,
        lastError: found.problems.length
          ? `SimpleFIN says: ${found.problems.join(' ')} Check your connections in SimpleFIN Bridge.`
          : null,
        lastFetchedAt: new Date(),
      })
      .where(inHousehold(db, bankConnections, eq(bankConnections.id, id))),
  ])
  return { accounts: found.accounts, issues: found.issues }
}

/** Bridge's problems as kept for the screen: each once, at most 20. */
function connectionIssues(
  found: ReadonlyArray<SimplefinIssue>,
): Array<ConnectionIssue> {
  const seen = new Set<string>()
  const kept: Array<ConnectionIssue> = []
  for (const { kind, message, connId, accountId } of found) {
    const key = `${kind}|${connId ?? ''}|${accountId ?? ''}|${message}`
    if (seen.has(key)) continue
    seen.add(key)
    kept.push({
      kind,
      message,
      ...(connId && { connId }),
      ...(accountId && { accountId }),
    })
  }
  return kept.slice(0, 20)
}

/**
 * Feed a discovered account into a Budgy Account, or stop (null). Card and
 * bank Accounts get purchases and balances; others (investments, loans) get
 * balances only.
 */
export async function mapBankAccount(
  db: HouseholdDatabase,
  input: { connectionId: string; providerId: string; account: string | null },
): Promise<void> {
  const where = inHousehold(
    db,
    bankAccounts,
    and(
      eq(bankAccounts.connectionId, input.connectionId),
      eq(bankAccounts.providerId, input.providerId),
    ),
  )
  const found = await db.select().from(bankAccounts).where(where).get()
  if (!found) throw new UserError('That bank account no longer exists.')
  let name: string | null = null
  if (input.account !== null) {
    const account = await findAccount(db, input.account)
    if (account.closed) throw new UserError('Reopen this account to link it.')
    linkable(found)
    const linked = await db
      .select({
        name: bankAccounts.name,
        connectionId: bankAccounts.connectionId,
        providerId: bankAccounts.providerId,
      })
      .from(bankAccounts)
      .where(
        inHousehold(db, bankAccounts, eq(bankAccounts.account, account.name)),
      )
      .get()
    if (
      linked &&
      (linked.connectionId !== found.connectionId ||
        linked.providerId !== found.providerId)
    )
      throw new UserError(
        `${account.name} is already linked to ${linked.name}.`,
      )
    name = account.name
  }
  if (name === found.account) return
  await db
    .update(bankAccounts)
    .set({ account: name, ...FRESH_HISTORY })
    .where(where)
}

type BankKey = { connectionId: string; providerId: string }

/**
 * Feed a Budgy Account from this bank account, or none, in place of `was`,
 * the one the Member saw. In one batch: a switch that can't be made leaves
 * the old link, and its history, as they were.
 */
export async function feedAccount(
  db: HouseholdDatabase,
  name: string,
  from: BankKey | null,
  was: BankKey | null,
): Promise<void> {
  const same = (a: BankKey | null | undefined, b: BankKey | null) =>
    a?.connectionId === b?.connectionId && a?.providerId === b?.providerId
  const account = await findAccount(db, name)
  const banks = await db
    .select()
    .from(bankAccounts)
    .where(inHousehold(db, bankAccounts))
  const now = banks.find((b) => b.account === account.name)
  if (same(now, from)) return
  const changed = () =>
    new ChangedError(
      `Someone else just changed what feeds ${account.name}. Your change wasn’t saved.`,
      account.name,
    )
  if (!same(now, was)) throw changed()
  const where = (b: BankKey, feeds: string | null) =>
    inHousehold(
      db,
      bankAccounts,
      and(
        eq(bankAccounts.connectionId, b.connectionId),
        eq(bankAccounts.providerId, b.providerId),
        feeds === null
          ? isNull(bankAccounts.account)
          : eq(bankAccounts.account, feeds),
      ),
    )
  const set = (b: BankKey, feeds: string | null, to: string | null) =>
    db
      .update(bankAccounts)
      .set({ account: to, ...FRESH_HISTORY })
      .where(where(b, feeds))
      .returning({ id: bankAccounts.providerId })
  /** The unique (household, account) index refuses one made meanwhile. */
  const meanwhile = (error: unknown): never => {
    const cause = error instanceof Error ? error.cause : null
    throw /UNIQUE constraint/.test(`${error} ${cause}`) ? changed() : error
  }
  if (!from) {
    if (now && !(await set(now, account.name, null)).length) throw changed()
    return
  }
  const found = banks.find((b) => same(b, from))
  if (!found || !found.present)
    throw new UserError('That bank account no longer exists.')
  if (account.closed) throw new UserError('Reopen this account to link it.')
  linkable(found)
  if (found.account)
    throw new UserError(`${found.name} already feeds ${found.account}.`)
  const link = set(from, null, account.name)
  if (!now) {
    if (!(await link.catch(meanwhile)).length) throw changed()
    return
  }
  // The old link goes only if the new one is still free to take its place.
  const free = exists(
    db
      .select({ one: sql`1` })
      .from(sql`${bankAccounts} as other`)
      .where(
        sql`other.household_id = ${db.householdId} and other.connection_id = ${from.connectionId} and other.provider_id = ${from.providerId} and other.account is null`,
      ),
  )
  const [, linked] = await db
    .batch([
      db
        .update(bankAccounts)
        .set({ account: null, ...FRESH_HISTORY })
        .where(and(where(now, account.name), free)),
      link,
    ])
    .catch(meanwhile)
  if (!linked.length) throw changed()
}

/**
 * A new link starts from nothing: its first sync reads back the whole
 * history window again (docs/adr/0014). Source IDs keep that from adding
 * anything twice.
 */
const FRESH_HISTORY = {
  problem: null,
  problemKind: null,
  syncedThrough: null,
  moneyInSince: null,
  historyFrom: null,
  historyComplete: false,
}

/** A discovered account Budgy can feed from. */
function linkable(found: { currency: string }) {
  if (found.currency.toUpperCase() !== 'USD')
    throw new UserError('Budgy only supports USD accounts.')
}

/** For a discovered account: a new Budgy Account for it, or an existing one. */
export type BankAccountChoice = {
  connectionId: string
  providerId: string
} & (
  | { create: Pick<Account, 'name' | 'owner' | 'kind' | 'institution'> }
  | { link: string }
)

/**
 * Add discovered accounts in one go: for each, make a Budgy Account and
 * link it, or link an existing one (the same checks as mapBankAccount). One
 * D1 batch, so a failure adds and links nothing.
 */
export async function addBankAccounts(
  db: HouseholdDatabase,
  choices: ReadonlyArray<BankAccountChoice>,
): Promise<{ added: number; linked: number }> {
  const [discovered, existing] = await Promise.all([
    db.select().from(bankAccounts).where(inHousehold(db, bankAccounts)),
    db.select().from(accounts).where(inHousehold(db, accounts)),
  ])
  const byName = new Map(existing.map((a) => [a.name.toLowerCase(), a]))
  const fed = new Map(
    discovered.flatMap((b) =>
      b.account ? [[b.account.toLowerCase(), b.name] as const] : [],
    ),
  )
  const chosen = new Set<string>()
  const names = new Set<string>()
  const statements = []
  let added = 0
  for (const choice of choices) {
    const key = JSON.stringify([choice.connectionId, choice.providerId])
    const found = discovered.find(
      (b) =>
        b.connectionId === choice.connectionId &&
        b.providerId === choice.providerId,
    )
    if (!found || !found.present)
      throw new UserError('That bank account no longer exists.')
    if (chosen.has(key)) throw new UserError(`${found.name} is chosen twice.`)
    chosen.add(key)
    if (found.account)
      throw new UserError(`${found.name} already feeds ${found.account}.`)
    linkable(found)
    let name: string
    if ('create' in choice) {
      name = choice.create.name.trim()
      if (byName.has(name.toLowerCase()))
        throw new UserError(`There's already an account named ${name}.`)
      statements.push(
        db.insert(accounts).values(
          householdRow(db, {
            name,
            sourceName: name,
            owner: choice.create.owner.trim() || 'Joint',
            kind: choice.create.kind,
            institution: choice.create.institution?.trim() || null,
            closed: false,
            securedBy: null,
          }),
        ),
      )
      added++
    } else {
      const account = byName.get(choice.link.trim().toLowerCase())
      if (!account) throw new UserError(`No account named "${choice.link}".`)
      if (account.closed)
        throw new UserError(`Reopen ${account.name} to link it.`)
      const feeding = fed.get(account.name.toLowerCase())
      if (feeding)
        throw new UserError(`${account.name} is already linked to ${feeding}.`)
      name = account.name
    }
    if (names.has(name.toLowerCase()))
      throw new UserError(`${name} is chosen for two bank accounts.`)
    names.add(name.toLowerCase())
    statements.push(
      db
        .update(bankAccounts)
        .set({ account: name, ...FRESH_HISTORY })
        .where(
          inHousehold(
            db,
            bankAccounts,
            and(
              eq(bankAccounts.connectionId, found.connectionId),
              eq(bankAccounts.providerId, found.providerId),
              isNull(bankAccounts.account),
            ),
          ),
        ),
    )
  }
  if (!statements.length) return { added: 0, linked: 0 }
  // The unique (household, account) index also refuses a link made
  // meanwhile, failing the whole batch.
  await db.batch(statements as [(typeof statements)[number]])
  return { added, linked: choices.length }
}

/** Forget a connection and its credential. Revoking it in Bridge is separate. */
export async function disconnectSimplefin(
  db: HouseholdDatabase,
  id: string,
): Promise<void> {
  await db.batch([
    db
      .delete(bankAccounts)
      .where(inHousehold(db, bankAccounts, eq(bankAccounts.connectionId, id))),
    db
      .delete(bankConnections)
      .where(inHousehold(db, bankConnections, eq(bankConnections.id, id))),
  ])
}

/** Connections and their accounts, never the credential. */
export async function listConnections(db: HouseholdDatabase) {
  const [connections, discovered] = await Promise.all([
    db
      .select({
        id: bankConnections.id,
        name: bankConnections.name,
        createdBy: bankConnections.createdBy,
        status: bankConnections.status,
        lastError: bankConnections.lastError,
        issues: bankConnections.issues,
        lastFetchedAt: bankConnections.lastFetchedAt,
        createdAt: bankConnections.createdAt,
      })
      .from(bankConnections)
      .where(inHousehold(db, bankConnections))
      .orderBy(bankConnections.createdAt),
    db
      .select({
        connectionId: bankAccounts.connectionId,
        providerId: bankAccounts.providerId,
        name: bankAccounts.name,
        institution: bankAccounts.institution,
        currency: bankAccounts.currency,
        account: bankAccounts.account,
        present: bankAccounts.present,
        syncedThrough: bankAccounts.syncedThrough,
        historyFrom: bankAccounts.historyFrom,
        historyComplete: bankAccounts.historyComplete,
        problem: bankAccounts.problem,
        problemKind: bankAccounts.problemKind,
        connId: bankAccounts.connId,
      })
      .from(bankAccounts)
      .where(inHousehold(db, bankAccounts))
      .orderBy(bankAccounts.institution, bankAccounts.name),
  ])
  return connections.map((c) => ({
    ...c,
    accounts: discovered.filter((a) => a.connectionId === c.id),
  }))
}
