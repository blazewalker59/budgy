/**
 * Bank connections from the iPhone app, on the real migrations with a
 * stand-in for SimpleFIN Bridge: a phone only reaches its own Household's,
 * no credential or token comes back, and two Members changing what feeds an
 * Account lose nothing silently (docs/adr/0017).
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { testDatabase } from '../../helpers/d1'
import type { DatabaseSync } from 'node:sqlite'
import type { CloudflareEnv } from '@/lib/db'
import type { BanksView } from '@/lib/api/banks'
import {
  bankAccounts,
  householdMembers,
  households,
  transactions,
  user,
} from '@/lib/db/schema'
import { createDevice } from '@/lib/api/devices'
import { serveApiV1 } from '@/lib/api/v1'
import { householdDatabase } from '@/lib/households/scope'
import { saveAccount } from '@/lib/ledger/accounts'
import { loadLedger } from '@/lib/ledger/queries'

const KEY = btoa(String.fromCharCode(...new Uint8Array(32).fill(7)))
const setup = (n: string) =>
  btoa(`https://beta-bridge.simplefin.org/simplefin/claim/${n}`)

let sqlite: DatabaseSync
let env: CloudflareEnv
let sam: string, riley: string, bob: string
let sent: Array<unknown>
let bridge: 'up' | 'revoked'
let scopes: Record<'a' | 'b', ReturnType<typeof householdDatabase>>

const account = (id: string, name: string, more = {}) => ({
  id,
  name,
  currency: 'USD',
  balance: '-25.00',
  'balance-date': 1797600000,
  org: { name: 'Example Bank' },
  transactions: [
    {
      id: `${id}-1`,
      posted: 1797500000,
      amount: '-12.34',
      description: 'Shop',
    },
  ],
  ...more,
})

beforeEach(async () => {
  vi.useFakeTimers({ now: new Date('2026-12-18T17:00:00Z'), toFake: ['Date'] })
  const made = testDatabase()
  sqlite = made.sqlite
  sqlite.exec('PRAGMA foreign_keys = ON')
  sent = []
  bridge = 'up'
  env = {
    DB: made.d1,
    BANK_CONNECTION_KEY: KEY,
    SYNC_QUEUE: { send: (m: unknown) => Promise.resolve(sent.push(m)) },
  } as unknown as CloudflareEnv
  vi.stubGlobal('fetch', (to: URL | string) => {
    const url = new URL(to)
    const claim = /claim\/(\w+)$/.exec(url.pathname)
    if (claim)
      return Promise.resolve(
        new Response(
          `https://u:secret${claim[1]}@beta-bridge.simplefin.org/simplefin`,
        ),
      )
    if (bridge === 'revoked')
      return Promise.resolve(new Response('', { status: 403 }))
    return Promise.resolve(
      Response.json({
        errors: [],
        accounts: [
          account('p0', 'Everyday Visa'),
          account('p1', 'Checking'),
          account('p2', 'Euro Savings', { currency: 'EUR' }),
        ],
      }),
    )
  })
  const { db, newClient } = made
  await db.insert(user).values(
    ['sam', 'riley', 'bob'].map((id) => ({
      id,
      name: id,
      email: `${id}@example.com`,
      emailVerified: true,
    })),
  )
  await db.insert(households).values([
    { id: 'a', name: 'A' },
    { id: 'b', name: 'B' },
  ])
  await db.insert(householdMembers).values([
    { householdId: 'a', memberId: 'sam', role: 'owner' },
    { householdId: 'a', memberId: 'riley', role: 'member' },
    { householdId: 'b', memberId: 'bob', role: 'owner' },
  ])
  scopes = {
    a: householdDatabase(newClient(), 'a'),
    b: householdDatabase(newClient(), 'b'),
  }
  for (const scope of Object.values(scopes))
    for (const name of ['Card', 'Spare'])
      await saveAccount(
        scope,
        {
          name,
          owner: 'Joint',
          kind: 'credit',
          institution: null,
          closed: false,
          securedBy: null,
        },
        true,
      )
  const phone = (memberId: string) =>
    createDevice(db, { id: `d-${memberId}`, memberId, name: 'iPhone' })
  sam = await phone('sam')
  riley = await phone('riley')
  bob = await phone('bob')
})

afterEach(() => {
  sqlite.close()
  vi.useRealTimers()
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
})

const call = (token: string, path: string, data?: unknown) =>
  serveApiV1(
    new Request(`https://budgy.test/api/v1/${path}`, {
      method: data === undefined ? 'GET' : 'POST',
      headers: {
        authorization: `Bearer ${token}`,
        ...(data !== undefined && { 'content-type': 'application/json' }),
      },
      body: data === undefined ? undefined : JSON.stringify(data),
    }),
    env,
  )
const banks = async (token: string) =>
  (await (await call(token, 'banks')).json()) as BanksView
async function connected(token = sam, n = 'one') {
  const sentTo = { name: 'SimpleFIN', token: setup(n) }
  const res = await call(token, 'banks/connect', sentTo)
  expect(res.status).toBe(200)
  const said = (await res.json()) as { banks: BanksView }
  return said.banks.connections[0]
}
const feeds = async (token: string) =>
  (await banks(token)).connections[0].accounts.map((a) => a.feeds)

describe('bank connections from a phone', () => {
  it('connects, and never says the token or credential back', async () => {
    const one = await connected()
    expect(one).toMatchObject({
      name: 'SimpleFIN',
      status: 'ready',
      syncing: 'Nothing linked yet',
      problem: null,
    })
    expect(one.accounts.map((a) => [a.name, a.kind, a.usable])).toEqual([
      ['Checking', 'checking', true],
      ['Euro Savings', 'savings', false],
      ['Everyday Visa', 'credit', true],
    ])
    const all = await (await call(riley, 'banks')).text()
    expect(all).toContain(one.id)
    expect(all).not.toMatch(/secret|simplefin\.org|encrypted|hash/i)
    expect((await banks(bob)).connections).toEqual([])
  })

  it('says it can’t connect where the server isn’t set up for it', async () => {
    env.BANK_CONNECTION_KEY = undefined
    expect((await banks(sam)).connects).toBe(false)
    const res = await call(sam, 'banks/connect', {
      name: 'x',
      token: setup('one'),
    })
    expect(res.status).toBe(400)
  })

  it('keeps every action to its own Household', async () => {
    const { id } = await connected()
    await connected(bob, 'two')
    const from = { connection: id, id: 'p0' }
    for (const [path, data] of [
      ['banks/refresh', { id }],
      ['banks/reconnect', { id, token: setup('three') }],
      ['banks/sync', { id }],
      ['banks/sync', { id, only: 'p0' }],
      ['banks/feed', { account: 'Card', from, was: null }],
      ['banks/add', { choices: [{ ...from, link: 'Card' }] }],
    ] as const)
      expect((await call(bob, path, data)).status, path).toBe(400)
    await call(bob, 'banks/disconnect', { id })
    expect((await banks(sam)).connections.map((c) => c.id)).toEqual([id])
    expect(await feeds(sam)).toEqual([null, null, null])
    for (const path of ['banks', 'banks/sync'])
      expect(
        (await call('nobody', path, path === 'banks' ? undefined : { id }))
          .status,
      ).toBe(401)
  })

  it('feeds an Account only from what was seen, and switches at once', async () => {
    const { id } = await connected()
    const [p0, p1, p2] = ['p0', 'p1', 'p2'].map((x) => ({
      connection: id,
      id: x,
    }))
    const feed = async (
      token: string,
      from: unknown,
      was: unknown,
      a = 'Card',
    ) => (await call(token, 'banks/feed', { account: a, from, was })).status
    expect(await feed(sam, p0, null)).toBe(200)
    expect(sent).toEqual([{ householdId: 'a', connectionId: id }])
    // Sent again after a lost answer.
    expect(await feed(sam, p0, null)).toBe(200)
    expect(await feed(riley, p1, null)).toBe(409)
    expect(await feed(riley, null, p1)).toBe(409)
    expect(await feeds(sam)).toEqual([null, null, 'Card'])
    expect(await feed(riley, p1, p0)).toBe(200)
    expect(await feeds(sam)).toEqual(['Card', null, null])
    // One that can't be made leaves the last as it was.
    await feed(sam, p0, null, 'Spare')
    await scopes.a.update(bankAccounts).set({ historyComplete: true })
    expect(await feed(sam, p0, p1)).toBe(400)
    expect(await feed(sam, p2, p1)).toBe(400)
    expect(await feeds(sam)).toEqual(['Card', null, 'Spare'])
    const kept = await scopes.a.select().from(bankAccounts)
    expect(kept.every((b) => b.historyComplete)).toBe(true)
    expect(await feed(sam, null, p1)).toBe(200)
    expect(await feeds(sam)).toEqual([null, null, 'Spare'])
  })

  it('two at once: one link, and the other is told', async () => {
    const { id } = await connected()
    const [p0, p1] = ['p0', 'p1'].map((x) => ({ connection: id, id: x }))
    const both = await Promise.all([
      call(sam, 'banks/feed', { account: 'Card', from: p0, was: null }),
      call(riley, 'banks/feed', { account: 'Card', from: p1, was: null }),
    ])
    expect(both.map((r) => r.status).sort()).toEqual([200, 409])
    expect((await feeds(sam)).filter(Boolean)).toEqual(['Card'])
  })

  it('adds what was found, all or none, then syncs it', async () => {
    const { id } = await connected()
    const create = {
      name: 'Visa',
      owner: 'Sam',
      kind: 'credit',
      institution: 'Example Bank',
    }
    const made = { connection: id, id: 'p0', create }
    const bad = { connection: id, id: 'p1', link: 'Nowhere' }
    expect(
      (await call(sam, 'banks/add', { choices: [made, bad] })).status,
    ).toBe(400)
    expect((await loadLedger(scopes.a)).accounts).toHaveLength(2)
    const res = await call(sam, 'banks/add', {
      choices: [made, { ...bad, link: 'Card' }],
    })
    expect(await res.json()).toMatchObject({ added: 1, linked: 2 })
    const synced = (await (await call(riley, 'banks/sync', { id })).json()) as {
      synced: Array<{ account: string; added: number }>
    }
    expect(synced.synced.map((s) => [s.account, s.added]).sort()).toEqual([
      ['Card', 1],
      ['Visa', 1],
    ])
    const bought = await scopes.a.select().from(transactions)
    expect(bought.map((t) => t.amount)).toEqual([1234, 1234])
    expect(
      (await scopes.b.select().from(transactions)).filter(
        (t) => t.householdId === 'b',
      ),
    ).toEqual([])
  })

  it('says it stopped, and a new token keeps its links', async () => {
    const { id } = await connected()
    const from = { connection: id, id: 'p0' }
    await call(sam, 'banks/feed', { account: 'Card', from, was: null })
    bridge = 'revoked'
    expect((await call(sam, 'banks/refresh', { id })).status).toBe(400)
    expect((await banks(riley)).connections[0]).toMatchObject({
      status: 'revoked',
      syncing: 'Paused',
      banks: [],
    })
    bridge = 'up'
    const again = { id, token: setup('two') }
    expect((await call(riley, 'banks/reconnect', again)).status).toBe(200)
    expect((await banks(sam)).connections[0].status).toBe('ready')
    expect(await feeds(sam)).toEqual([null, null, 'Card'])
    await call(sam, 'banks/disconnect', { id })
    expect((await banks(riley)).connections).toEqual([])
  })
})
