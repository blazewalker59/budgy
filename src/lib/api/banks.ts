/**
 * Bank connections from the iPhone app (docs/adr/0017), through the same
 * functions as the web's (docs/adr/0010, 0014). Never sends the credential,
 * nor says a setup token back.
 */
import { z } from 'zod'
import type { CloudflareEnv } from '@/lib/db'
import type { HouseholdDatabase } from '@/lib/households/scope'
import { accountInput, guessAccountKind } from '@/lib/model/accounts'
import { connectionHealth, syncingLabel } from '@/lib/model/bankHealth'
import { bankKeys, connectionKeyReady, currentKey } from '@/lib/updates/crypto'
import {
  MAX_CONNECTIONS,
  addBankAccounts,
  connectSimplefin,
  disconnectSimplefin,
  discoverAccounts,
  feedAccount,
  listConnections,
  reconnectSimplefin,
} from '@/lib/updates/connections'
import { syncConnection } from '@/lib/updates/sync'
import { queueAccountRetry, queueFirstSync } from '@/lib/updates/syncQueue'

export type BanksView = Awaited<ReturnType<typeof banksView>>

export async function banksView(scope: HouseholdDatabase, env: CloudflareEnv) {
  const all = await listConnections(scope)
  return {
    /** Whether one more can be connected. */
    connects:
      connectionKeyReady(currentKey(bankKeys(env))) &&
      all.length < MAX_CONNECTIONS,
    connections: all.map((c) => {
      const health = connectionHealth(c.accounts, c.issues)
      const stopped = c.status === 'revoked' || c.status === 'payment_required'
      return {
        id: c.id,
        name: c.name,
        by: c.createdBy,
        status: c.status,
        syncing: stopped ? 'Paused' : syncingLabel(health),
        /** In seconds. */
        checked:
          c.lastFetchedAt && Math.floor(c.lastFetchedAt.getTime() / 1000),
        /** What's wrong with all of it; `banks` has what's wrong with some. */
        problem:
          stopped || (c.status === 'attention' && !c.issues)
            ? c.lastError
            : null,
        banks: stopped ? [] : health.banks,
        accounts: c.accounts.map((a) => ({
          id: a.providerId,
          name: a.name,
          bank: a.institution,
          kind: guessAccountKind(a.name),
          /** The Budgy Account it feeds. */
          feeds: a.account,
          usable: a.present && a.currency.toUpperCase() === 'USD',
          problem: a.account ? a.problem : null,
        })),
      }
    }),
  }
}

interface Caller {
  scope: HouseholdDatabase
  env: CloudflareEnv
  email: string
}
type Extra = Record<string, unknown>
interface Route {
  input: z.ZodType
  run: (caller: Caller, sent: never) => Promise<Extra | void>
}
const route = <T>(
  input: z.ZodType<T>,
  run: (caller: Caller, sent: T) => Promise<Extra | void>,
): Route => ({ input, run })

const KEY = z.string().min(1).max(64)
const TOKEN = z.string().trim().min(1).max(4096)
const bank = { connection: KEY, id: z.string().min(1).max(200) }
const bankInput = z.object(bank)

export const BANKS: Partial<Record<string, Route>> = {
  'POST banks/connect': route(
    z.object({ name: z.string().trim().min(1).max(60), token: TOKEN }),
    async ({ scope, env, email }, { name, token }) => {
      const input = { name, setupToken: token }
      await connectSimplefin(scope, { email }, input, bankKeys(env))
    },
  ),
  /** A new setup token where Bridge stopped taking the last; links stay. */
  'POST banks/reconnect': route(
    z.object({ id: KEY, token: TOKEN }),
    ({ scope, env }, { id, token }) =>
      reconnectSimplefin(scope, { id, setupToken: token }, bankKeys(env)),
  ),
  /** Which accounts Bridge shares now. */
  'POST banks/refresh': route(z.object({ id: KEY }), ({ scope, env }, { id }) =>
    discoverAccounts(scope, id, bankKeys(env)),
  ),
  'POST banks/disconnect': route(z.object({ id: KEY }), ({ scope }, { id }) =>
    disconnectSimplefin(scope, id),
  ),
  /** What feeds a Budgy Account from now on, or nothing. */
  'POST banks/feed': route(
    z.object({
      account: z.string().min(1).max(60),
      from: bankInput.nullable(),
      was: bankInput.nullable(),
    }),
    async ({ scope, env }, { account, from, was }) => {
      const key = (b: typeof from) =>
        b && { connectionId: b.connection, providerId: b.id }
      await feedAccount(scope, account, key(from), key(was))
      if (from) await queueFirstSync(scope, [from.connection], env.SYNC_QUEUE)
    },
  ),
  /** Each made an Account, or linked to one that's here. All or none. */
  'POST banks/add': route(
    z.object({
      choices: z
        .array(
          z.union([
            z.object({
              ...bank,
              create: accountInput.pick({
                name: true,
                owner: true,
                kind: true,
                institution: true,
              }),
            }),
            z.object({ ...bank, link: z.string().trim().min(1).max(60) }),
          ]),
        )
        .min(1)
        .max(50),
    }),
    async ({ scope, env }, { choices }) => {
      const done = await addBankAccounts(
        scope,
        choices.map(({ connection, id, ...what }) => ({
          connectionId: connection,
          providerId: id,
          ...what,
        })),
      )
      const from = choices.map((c) => c.connection)
      await queueFirstSync(scope, from, env.SYNC_QUEUE)
      return done
    },
  ),
  /** One connection, or one account of it that failed. */
  'POST banks/sync': route(
    z.object({ id: KEY, only: z.string().min(1).max(200).optional() }),
    async ({ scope, env }, { id, only }) => {
      const results = await syncConnection(scope, id, bankKeys(env), fetch, {
        ...(only !== undefined && { only: [only] }),
      })
      if (only === undefined)
        await queueAccountRetry(scope, id, results, env.SYNC_QUEUE)
      return {
        synced: results.map((r) => ({
          account: r.account,
          added: r.added ?? 0,
          moneyIn: r.moneyIn ?? 0,
          error: r.error ?? null,
        })),
      }
    },
  ),
}
