/**
 * What the iPhone reads and does that isn't in the Ledger's change number:
 * how Accounts update, a file's purchases and balances, Shortcut and Agent
 * tokens, setup, and starting a Household. On the real migrations: a phone
 * only reaches its own Household's, and a token is said once
 * (docs/adr/0017).
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { testDatabase } from '../../helpers/d1'
import type { DatabaseSync } from 'node:sqlite'
import type { CloudflareEnv } from '@/lib/db'
import type { AccountsView } from '@/lib/api/accountsView'
import type { OverviewView } from '@/lib/api/views'
import type { AgentsView } from '@/lib/api/agents'
import type { SetupView } from '@/lib/api/setupView'
import type { FileView, UpdatesView } from '@/lib/api/updates'
import type { AccountKind } from '@/lib/model/types'
import { serveMcp } from '@/lib/agents/endpoint'
import { createDevice } from '@/lib/api/devices'
import { serveApiV1 } from '@/lib/api/v1'
import { householdMembers, households, user } from '@/lib/db/schema'
import { householdDatabase } from '@/lib/households/scope'
import { saveAccount } from '@/lib/ledger/accounts'
import { loadLedger } from '@/lib/ledger/queries'
import { MAX_EXPORT_BYTES, UPLOAD_PATH } from '@/lib/updates/exports'
import { serveUpload } from '@/lib/updates/uploadEndpoint'

const BASE = 'https://budgy.test'
let sqlite: DatabaseSync
let env: CloudflareEnv
let sam: string, riley: string, bob: string, fresh: string, guest: string
let scopes: Record<'a' | 'b', ReturnType<typeof householdDatabase>>

beforeEach(async () => {
  vi.useFakeTimers({ now: new Date('2026-12-18T17:00:00Z'), toFake: ['Date'] })
  const made = testDatabase()
  sqlite = made.sqlite
  sqlite.exec('PRAGMA foreign_keys = ON')
  env = {
    DB: made.d1,
    ALLOWED_EMAILS: 'fresh@example.com',
  } as unknown as CloudflareEnv
  const { db, newClient } = made
  await db.insert(user).values(
    ['sam', 'riley', 'bob', 'fresh', 'guest'].map((id) => ({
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
  const kinds: Array<[string, AccountKind]> = [
    ['Card', 'credit'],
    ['Checking', 'checking'],
    ['Fund', 'brokerage'],
  ]
  for (const scope of Object.values(scopes))
    for (const [name, kind] of kinds)
      await saveAccount(
        scope,
        {
          name,
          owner: 'Joint',
          kind,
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
  fresh = await phone('fresh')
  guest = await phone('guest')
})

afterEach(() => {
  sqlite.close()
  vi.useRealTimers()
})

const call = (token: string, path: string, data?: unknown) =>
  serveApiV1(
    new Request(`${BASE}/api/v1/${path}`, {
      method: data === undefined ? 'GET' : 'POST',
      headers: {
        authorization: `Bearer ${token}`,
        ...(data !== undefined && { 'content-type': 'application/json' }),
      },
      body: data === undefined ? undefined : JSON.stringify(data),
    }),
    env,
  )
const ok = async <T>(token: string, path: string, data?: unknown) => {
  const res = await call(token, path, data)
  const text = await res.text()
  expect(res.status, text).toBe(200)
  return JSON.parse(text) as T
}
const refused = async (token: string, path: string, data: unknown) => {
  const res = await call(token, path, data)
  expect(res.status).toBe(400)
  return ((await res.json()) as { error: { message: string } }).error.message
}
const update = async (token: string, name: string) =>
  (await ok<UpdatesView>(token, 'updates')).accounts.find(
    (a) => a.name === name,
  )!

const CARD = [
  'Date,Description,Amount',
  '12/01/2026,Corner Shop,12.50',
  '12/03/2026,Book Store,20.00',
  '12/05/2026,Payment Thank You,-100.00',
].join('\n')
const save = (account: string, text: string, more = {}) => ({
  account,
  text,
  purchases: true,
  balances: true,
  ...more,
})

describe('a file', () => {
  it('is shown before it’s saved, then saved once', async () => {
    const look = await ok<FileView>(sam, 'uploads/look', {
      account: 'Card',
      text: CARD,
    })
    expect(look).toMatchObject({
      format: 'spending-positive',
      balances: null,
      asksBalance: true,
      purchases: {
        added: 2,
        here: 0,
        left: 1,
        from: '2026-12-01',
        to: '2026-12-05',
        uncategorized: 2,
        some: [{ what: 'Corner Shop', amount: 1250 }, { amount: 2000 }],
      },
    })
    expect((await loadLedger(scopes.a)).txns).toEqual([])

    const done = await ok<{ saved: FileView; reread: boolean }>(
      sam,
      'uploads/save',
      save('Card', CARD),
    )
    expect(done.saved.purchases).toMatchObject({ added: 2, here: 0 })
    expect(done.reread).toBe(true)
    // Again, as after a lost answer: they're here already.
    const again = await ok<{ saved: FileView }>(
      riley,
      'uploads/save',
      save('Card', CARD),
    )
    expect(again.saved.purchases).toMatchObject({ added: 0, here: 2 })
    expect((await loadLedger(scopes.a)).txns).toHaveLength(2)
    expect((await loadLedger(scopes.b)).txns).toEqual([])
  })

  it('reads the other way round when told to', async () => {
    const text = CARD.replace('12.50', '-12.50').replace('20.00', '-20.00')
    const look = (format?: string) =>
      ok<FileView>(sam, 'uploads/look', { account: 'Card', text, format })
    expect((await look()).format).toBe('money-out-negative')
    expect((await look()).purchases).toMatchObject({ added: 2 })
    const other = await look('spending-positive')
    expect(other.purchases!.some[0]).toMatchObject({ amount: -1250 })
  })

  it('keeps a bank Account’s money in, and reads its own column names', async () => {
    const bank =
      'Date,Description,Amount\n12/01/2026,Shop,-10\n12/02/2026,Cafe,-5\n12/03/2026,Payroll deposit,900'
    const { saved } = await ok<{ saved: FileView }>(
      sam,
      'uploads/save',
      save('Checking', bank),
    )
    expect(saved.purchases).toMatchObject({ added: 2, moneyIn: 1 })

    const own =
      'Posted On,Merchant Name,Amount Spent\n12/01/2026,Kiosk,4\n12/02/2026,Diner,6'
    const look = await ok<FileView>(sam, 'uploads/look', {
      account: 'Card',
      text: own,
    })
    expect(look.purchases).toMatchObject({ added: 2 })
    // One line of it can't be read: nothing is, rather than some.
    expect(
      await refused(sam, 'uploads/look', {
        account: 'Card',
        text: `${own}\nsoon,Diner,6`,
      }),
    ).toMatch(/missing a date, description or amount/)
  })

  it('can be balances, added to those here or in their place', async () => {
    const text = 'Date,Balance\n2026-10-31,1000.00\n2026-11-30,1100.50'
    const look = await ok<FileView>(sam, 'uploads/look', {
      account: 'Fund',
      text,
    })
    expect(look).toMatchObject({
      purchases: null,
      asksBalance: false,
      balances: { count: 2, here: 0, last: { amount: 110050 }, worked: false },
    })
    await ok(sam, 'uploads/save', save('Fund', text))
    const later = 'Date,Balance\n2026-12-01,1200'
    await ok(sam, 'uploads/save', save('Fund', later))
    const held = async (k: 'a' | 'b') =>
      (await loadLedger(scopes[k])).balances.map((b) => b.amount)
    expect(await held('a')).toEqual([100000, 110050, 120000])
    await ok(
      sam,
      'uploads/save',
      save('Fund', later, { replaceBalances: true }),
    )
    expect(await held('a')).toEqual([120000])
    expect(await held('b')).toEqual([])
  })

  it('works balances back from one the person knows', async () => {
    const sent = {
      account: 'Card',
      text: CARD.replaceAll('12/01', '11/01'),
      known: { date: '2026-12-18', amount: 5000 },
    }
    const { balances } = await ok<FileView>(sam, 'uploads/look', sent)
    // Before December's $20 of purchases and $100 payment.
    expect(balances).toMatchObject({
      worked: true,
      first: { date: '2026-11-30', amount: 13000 },
      last: { date: '2026-12-18', amount: 5000 },
    })
    await ok(sam, 'uploads/save', { ...save('Card', sent.text), ...sent })
    expect((await loadLedger(scopes.a)).balances).toHaveLength(2)
  })

  it('is refused with nothing in it, too large, or for no Account', async () => {
    const look = (account: string, text: string) =>
      refused(sam, 'uploads/look', { account, text })
    expect(await look('Card', 'hello')).toMatch(/no dates and amounts/)
    expect(await look('Nope', CARD)).toMatch(/No account named/)
    expect(await look('Card', 'x'.repeat(MAX_EXPORT_BYTES + 1))).toMatch(/over/)
    const huge = 'x'.repeat(MAX_EXPORT_BYTES * 2 + 100_000)
    expect(
      (await call(sam, 'uploads/look', { account: 'Card', text: huge })).status,
    ).toBe(413)
    // Everything else a phone sends stays small.
    expect(
      (
        await call(sam, 'purchases/note', {
          id: 't',
          note: 'x'.repeat(300_000),
        })
      ).status,
    ).toBe(413)
  })
})

describe('Accounts of one person, or one kind', () => {
  it('come to what only theirs do, in the phone’s own Household', async () => {
    const own = (name: string, owner: string, kind: AccountKind) =>
      saveAccount(
        scopes.a,
        {
          name,
          owner,
          kind,
          institution: null,
          closed: false,
          securedBy: null,
        },
        true,
      )
    await own('Kim Savings', 'Kim', 'savings')
    await own('Kim Card', 'Kim', 'credit')
    const held: Array<[string, number]> = [
      ['Kim Savings', 90000],
      ['Kim Card', 20000],
      ['Checking', 50000],
    ]
    for (const [account, amount] of held)
      for (const date of ['2026-11-01', '2026-12-01'])
        await ok(sam, 'balances/save', { account, date, amount, was: null })
    const view = (query: string, who = sam) =>
      ok<AccountsView>(who, `accounts${query}`)
    expect((await view('')).worth.net).toBe(120000)
    const kim = await view('?person=Kim')
    expect(kim.worth).toMatchObject({ assets: 90000, debts: 20000, net: 70000 })
    expect(kim.time.net.at(-1)).toBe(70000)
    expect(kim.accounts.map((a) => a.name).sort()).toEqual([
      'Kim Card',
      'Kim Savings',
    ])
    expect(kim.owners).toContain('Joint')
    expect((await view('?kind=Cash')).worth.net).toBe(140000)
    expect((await view('?person=Kim&kind=Cash')).worth.net).toBe(90000)
    expect((await view('?kind=Nope')).accounts).toEqual([])
    expect((await view('?person=Kim', bob)).accounts).toEqual([])
  })

  it('a month reads as a message', async () => {
    await ok(sam, 'uploads/save', save('Card', CARD))
    const said = async (who: string, query = '') =>
      (await ok<OverviewView>(who, `overview${query}`)).summary
    expect(await said(sam)).toMatch(
      /^December 2026\nEveryday: \$33\n[^]*- Book Store: \$20 \(1\)\n- Corner Shop: \$13 \(1\)$/,
    )
    const lens = encodeURIComponent(JSON.stringify({ people: ['Joint'] }))
    expect(await said(sam, `?lens=${lens}`)).toMatch(/^December 2026 \(Joint\)/)
    expect(await said(bob)).not.toContain('Shop')
  })
})

describe('how an Account updates', () => {
  it('says what needs someone, and nobody else’s', async () => {
    expect(await update(sam, 'Card')).toMatchObject({
      line: 'Not set up yet',
      needs: true,
      ask: 'setup',
      way: 'hand',
    })
    expect(await update(sam, 'Fund')).toMatchObject({
      line: 'No balance yet',
      needs: false,
      ask: 'balance',
    })
    await ok(sam, 'uploads/save', save('Card', CARD))
    expect(await update(riley, 'Card')).toMatchObject({
      line: 'Uploaded by hand · just now',
      last: { added: 2 },
      format: 'spending-positive',
    })
    expect((await update(bob, 'Card')).line).toBe('Not set up yet')
  })

  it('makes a Shortcut’s token, said once, for its own Account only', async () => {
    const { token, updates } = await ok<{
      token: string
      updates: UpdatesView
    }>(sam, 'uploads/token', { account: 'Card', format: 'spending-positive' })
    expect(updates.url).toBe(`${BASE}${UPLOAD_PATH}`)
    const text = await (await call(riley, 'updates')).text()
    expect(text).not.toContain(token)
    const [shortcut] = (await update(riley, 'Card')).shortcuts
    expect(shortcut).toMatchObject({ by: 'sam@example.com', used: null })
    expect((await update(bob, 'Card')).shortcuts).toEqual([])

    const send = () =>
      serveUpload(
        new Request(`${BASE}${UPLOAD_PATH}`, {
          method: 'POST',
          headers: { authorization: `Bearer ${token}` },
          body: CARD,
        }),
        env,
      )
    expect((await send()).status).toBe(200)
    expect(await update(sam, 'Card')).toMatchObject({
      way: 'shortcut',
      line: 'Shortcut · just now',
      needs: false,
    })
    // Another Household can't stop it; anyone in this one can.
    await ok(bob, 'uploads/revoke', { id: shortcut!.id })
    expect((await send()).status).toBe(200)
    await ok(riley, 'uploads/revoke', { id: shortcut!.id })
    expect((await send()).status).toBe(401)
    // It was never a phone's.
    expect((await call(token, 'overview')).status).toBe(401)
  })
})

describe('Agents’ tokens', () => {
  const mcp = (token: string) =>
    serveMcp(
      new Request(`${BASE}/mcp`, {
        method: 'POST',
        headers: {
          authorization: `Bearer ${token}`,
          'content-type': 'application/json',
          accept: 'application/json, text/event-stream',
        },
        body: JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'ping' }),
      }),
      env,
    )

  it('are each Member’s own, said once and stopped at once', async () => {
    const made = await ok<{ token: string; agents: AgentsView }>(
      sam,
      'agents/create',
      { name: 'Digest', edits: false },
    )
    expect(made.agents).toMatchObject({
      url: `${BASE}/mcp`,
      tokens: [{ name: 'Digest', edits: false, used: null }],
    })
    expect(await (await call(sam, 'agents')).text()).not.toContain(made.token)
    expect((await mcp(made.token)).status).toBe(200)
    expect((await call(made.token, 'overview')).status).toBe(401)

    const { id } = made.agents.tokens[0]!
    for (const other of [riley, bob]) {
      expect((await ok<AgentsView>(other, 'agents')).tokens).toEqual([])
      await ok(other, 'agents/revoke', { id })
    }
    expect((await mcp(made.token)).status).toBe(200)
    await ok(sam, 'agents/revoke', { id })
    expect((await mcp(made.token)).status).toBe(401)
    expect((await ok<AgentsView>(sam, 'agents')).tokens).toEqual([])
  })
})

describe('setup', () => {
  const step = async (token: string, id: string) =>
    (await ok<SetupView>(token, 'setup')).steps.find((s) => s.id === id)

  it('shows each step as the Household has it, and keeps what’s said', async () => {
    expect(await step(sam, 'connect')).toMatchObject({ done: true })
    expect(await step(sam, 'partner')).toMatchObject({ done: true })
    expect(await step(bob, 'partner')).toMatchObject({ done: false })
    await ok(bob, 'setup/mark', { step: 'partner', mark: 'skipped' })
    await ok(bob, 'setup/mark', { step: 'categories', mark: 'done' })
    expect(await step(bob, 'partner')).toMatchObject({ skipped: true })
    expect(await step(bob, 'categories')).toMatchObject({ done: true })
    expect(await step(sam, 'categories')).toMatchObject({ done: false })
    await ok(sam, 'setup/mark', { dismissed: true })
    expect((await ok<SetupView>(riley, 'setup')).dismissed).toBe(true)
    expect((await ok<SetupView>(bob, 'setup')).dismissed).toBe(false)
    expect((await call(sam, 'setup/mark', { step: 'nope' })).status).toBe(400)
  })
})

describe('starting a Household', () => {
  interface Me {
    household: { id: string; name: string } | null
    starts: boolean
  }

  it('is for someone let in on their own, once', async () => {
    expect(await ok<Me>(fresh, 'me')).toMatchObject({
      household: null,
      starts: true,
    })
    expect(
      (await ok<{ zones: Array<unknown> }>(fresh, 'household/zones')).zones
        .length,
    ).toBeGreaterThan(300)
    const { household } = await ok<Me>(fresh, 'household/start', {
      name: 'Ours',
      timeZone: 'America/Chicago',
      people: ['Kim'],
    })
    expect(await ok<Me>(fresh, 'me')).toMatchObject({
      household,
      starts: false,
    })
    const house = await ok<{ basics: unknown; manage: boolean }>(
      fresh,
      'household',
    )
    expect(house).toMatchObject({
      basics: { name: 'Ours', timeZone: 'America/Chicago', people: ['Kim'] },
      manage: true,
    })
    expect((await call(fresh, 'overview')).status).toBe(200)
    expect(
      await refused(fresh, 'household/start', { name: 'Another' }),
    ).toMatch(/already/)
    expect(await refused(sam, 'household/start', { name: 'Another' })).toBe(
      'Budgy is invitation-only for now. Open the invitation link you were sent to join a Household.',
    )
  })

  it('isn’t for anyone else', async () => {
    const res = await call(guest, 'household/start', { name: 'Ours' })
    expect([400, 403]).toContain(res.status)
  })
})
