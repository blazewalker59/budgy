/// <reference types="@cloudflare/workers-types" />
/**
 * The Worker the sync-queue model runs (sync-queue.system.ts): the production
 * queue consumer (src/lib/updates/syncQueue.ts), and a `POST /enqueue` that
 * sends a message as the cron does. TanStack Start's entry (src/server.ts)
 * imports Vite's virtual modules, so the model loads this instead.
 *
 * SimpleFIN is tear's fake `simplefin` service. The client only calls
 * Bridge's own HTTPS hosts, so the transport, the network boundary, sends
 * each request's path and query to the fake's URL instead.
 *
 * The first invocation of a trial applies `drizzle/*.sql` to D1 and links
 * one Household's connection: a card that has its history (routine syncs
 * only) and a checking account reading back its history.
 */
import { readFileSync, readdirSync } from 'node:fs'
import type { SyncMessage } from '@/lib/updates/syncQueue'
import { consumeSyncBatch } from '@/lib/updates/syncQueue'
import { bankKeys, encryptAccess } from '@/lib/updates/crypto'
import { dbFromD1 } from '@/lib/db'
import {
  accounts,
  bankAccounts,
  bankConnections,
  households,
} from '@/lib/db/schema'

export const HOUSEHOLD = 'h'
export const CONNECTION = 'c1'
/** The credential: never stored in plaintext. */
export const ACCESS =
  'https://model-user:model-secret@beta-bridge.simplefin.org/simplefin'

interface Env {
  DB: D1Database
  SYNC_QUEUE: Queue<SyncMessage>
  BANK_CONNECTION_KEY: string
  SIMPLEFIN_URL: string
}

const MIGRATIONS = new URL('../../../drizzle/', import.meta.url)

let ready: Promise<void> | undefined
function setUp(env: Env) {
  ready ??= (async () => {
    const [{ n }] = (
      await env.DB.prepare(
        "select count(*) as n from sqlite_master where name = 'households'",
      ).all<{ n: number }>()
    ).results
    if (n) return
    // One batch: each D1 call is a settle round on tear's host.
    const statements = readdirSync(MIGRATIONS)
      .filter((f) => f.endsWith('.sql'))
      .sort()
      .flatMap((file) =>
        readFileSync(new URL(file, MIGRATIONS), 'utf8')
          .split('--> statement-breakpoint')
          .map((s) => s.trim())
          .filter(Boolean),
      )
    await env.DB.batch(statements.map((s) => env.DB.prepare(s)))
    const db = dbFromD1(env.DB)
    await db.insert(households).values({ id: HOUSEHOLD, name: 'Model' })
    await db.insert(accounts).values(
      (['Card', 'Checking'] as const).map((name) => ({
        householdId: HOUSEHOLD,
        name,
        sourceName: name,
        owner: 'Joint',
        kind: name === 'Card' ? ('credit' as const) : ('checking' as const),
      })),
    )
    await db.insert(bankConnections).values({
      householdId: HOUSEHOLD,
      id: CONNECTION,
      name: 'Bridge',
      createdBy: 'model',
      encryptedAccess: await encryptAccess(
        ACCESS,
        env.BANK_CONNECTION_KEY,
        `simplefin:${HOUSEHOLD}:${CONNECTION}`,
      ),
      accessHash: 'model-access',
      status: 'ready',
    })
    await db.insert(bankAccounts).values([
      {
        householdId: HOUSEHOLD,
        connectionId: CONNECTION,
        providerId: 'ACT-1',
        name: 'Card',
        institution: 'Bank',
        currency: 'USD',
        account: 'Card',
        syncedThrough: '2025-12-20',
        historyComplete: true,
      },
      {
        householdId: HOUSEHOLD,
        connectionId: CONNECTION,
        providerId: 'ACT-2',
        name: 'Checking',
        institution: 'Bank',
        currency: 'USD',
        account: 'Checking',
      },
    ])
  })()
  return ready
}

/** Bridge's URL, as the client builds it, sent to the fake service. */
const toFake =
  (base: string): typeof fetch =>
  (input, init) => {
    const url = new URL(String(input))
    // The client's 20 s timeout is a real-time AbortSignal; tear's clock
    // decides when a held call ends.
    const { signal: _signal, ...rest } = init ?? {}
    return fetch(`${base}${url.pathname}${url.search}`, rest)
  }

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    await setUp(env)
    const url = new URL(request.url)
    if (request.method === 'POST' && url.pathname === '/enqueue') {
      await env.SYNC_QUEUE.send(await request.json<SyncMessage>())
      return Response.json({ queued: true })
    }
    return new Response('not found', { status: 404 })
  },

  async queue(batch: MessageBatch<unknown>, env: Env): Promise<void> {
    await setUp(env)
    await consumeSyncBatch(
      env.DB,
      batch,
      bankKeys(env),
      toFake(env.SIMPLEFIN_URL),
      env.SYNC_QUEUE,
    )
  },
}
