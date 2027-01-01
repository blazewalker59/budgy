/**
 * The iPhone app's API, end to end on the real migrations: who gets in, that
 * a phone only ever sees its own Household, and that two Members changing
 * the same thing lose nothing silently (docs/adr/0017).
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { and, eq } from 'drizzle-orm'
import { testDatabase } from '../../helpers/d1'
import type { DatabaseSync } from 'node:sqlite'
import type { CloudflareEnv, Database } from '@/lib/db'
import type { AccountsView } from '@/lib/api/accountsView'
import type { HouseholdView } from '@/lib/api/householdView'
import type { PlanView } from '@/lib/api/planView'
import type {
  OverviewView,
  PurchasesView,
  RulesView,
  SortView,
  SpendingView,
} from '@/lib/api/views'
import type { Plan, SavedLens } from '@/lib/model/types'
import {
  apiTokens,
  bankAccounts,
  householdMembers,
  households,
  imports,
  moneyIn,
  storeRules,
  transactions,
  user,
} from '@/lib/db/schema'
import { MAX_DEVICES, createDevice, revokeDevice } from '@/lib/api/devices'
import { serveApiV1 } from '@/lib/api/v1'
import { createToken } from '@/lib/agents/tokens'
import { serveMcp } from '@/lib/agents/endpoint'
import { serveUpload } from '@/lib/updates/uploadEndpoint'
import { UPLOAD_PATH } from '@/lib/updates/exports'
import { householdDatabase, householdRow } from '@/lib/households/scope'
import { loadLedger, moveTransaction } from '@/lib/ledger/queries'
import { saveTarget } from '@/lib/ledger/targets'
import { savePlannedExpense } from '@/lib/ledger/plans'
import { saveStoreRule } from '@/lib/ledger/storeRules'
import { netWorth } from '@/lib/model/accounts'
import { buildBook } from '@/lib/model/book'
import { categoryOf } from '@/lib/model/ledger'
import { monthView } from '@/lib/model/month'
import { monthPace, spendLevels } from '@/lib/model/pace'
import { everydayRings } from '@/lib/model/rings'
import { MIX_COLORS } from '@/lib/format'

const BASE = 'https://budgy.test'
const NOW = new Date('2026-12-18T17:00:00Z')

let sqlite: DatabaseSync
let db: Database
let newClient: () => Database
let env: CloudflareEnv
/** Sam and Riley share Household a; Bob has b. */
let sam: string, riley: string, bob: string

const buy = (id: string, store: string, amount: number, more = {}) => ({
  id,
  date: '2026-12-10',
  month: '2026-12',
  account: 'Card',
  description: store,
  store,
  sourceCategory: 'Uncategorized',
  amount,
  importId: 'i',
  ...more,
})

beforeEach(async () => {
  vi.useFakeTimers({ now: NOW, toFake: ['Date'] })
  const made = testDatabase()
  ;({ sqlite, db, newClient } = made)
  sqlite.exec('PRAGMA foreign_keys = ON')
  env = { DB: made.d1 } as CloudflareEnv
  await db.insert(user).values(
    ['sam', 'riley', 'bob', 'new'].map((id) => ({
      id,
      name: id,
      email: `${id}@example.com`,
      emailVerified: true,
    })),
  )
  env.ALLOWED_EMAILS = 'new@example.com'
  await db.insert(households).values([
    { id: 'a', name: 'A', timeZone: 'America/New_York' },
    { id: 'b', name: 'B', timeZone: 'Pacific/Auckland' },
  ])
  await db.insert(householdMembers).values([
    { householdId: 'a', memberId: 'sam', role: 'owner' },
    { householdId: 'a', memberId: 'riley', role: 'member' },
    { householdId: 'b', memberId: 'bob', role: 'owner' },
  ])
  for (const id of ['a', 'b']) {
    const scope = householdDatabase(newClient(), id)
    await scope.insert(imports).values(
      householdRow(scope, {
        id: 'i',
        fileName: 'f',
        account: null,
        importedBy: 'm',
        added: 1,
        skipped: 0,
      }),
    )
    await scope.insert(transactions).values(
      [
        buy('t1', `Corner ${id}`, 1234),
        buy('t2', `Corner ${id}`, 1000, {
          date: '2026-11-03',
          month: '2026-11',
        }),
        buy('t3', `Books ${id}`, 2050),
        buy('t4', `Books ${id}`, 999, { sourceCategory: 'Shopping' }),
      ].map((t) => householdRow(scope, t)),
    )
  }
  const phone = (memberId: string) =>
    createDevice(db, { id: `d-${memberId}`, memberId, name: 'iPhone' })
  sam = await phone('sam')
  riley = await phone('riley')
  bob = await phone('bob')
})

afterEach(() => {
  sqlite.close()
  vi.useRealTimers()
  vi.restoreAllMocks()
})

const get = (token: string | null, path: string, headers = {}) =>
  serveApiV1(
    new Request(`${BASE}/api/v1/${path}`, {
      headers: {
        ...(token ? { authorization: `Bearer ${token}` } : {}),
        ...headers,
      },
    }),
    env,
  )
const post = (token: string, path: string, body: unknown) =>
  serveApiV1(
    new Request(`${BASE}/api/v1/${path}`, {
      method: 'POST',
      headers: {
        authorization: `Bearer ${token}`,
        'content-type': 'application/json',
      },
      body: JSON.stringify(body),
    }),
    env,
  )
const read = async <T>(token: string, path: string) =>
  (await (await get(token, path)).json()) as T
const purchase = async (token: string, id: string) =>
  (await read<PurchasesView>(token, 'purchases')).items.find(
    (p) => p.id === id,
  )!

interface Changed {
  overviews: Array<OverviewView>
  sort: SortView
  purchases: PurchasesView['items']
  undo?: { was: string | null; cleared: Array<string> }
  tag: string
}
interface Failure {
  error: { code: string; message: string; now?: string | number | null }
}

describe('who gets in', () => {
  it('needs a phone’s own token', async () => {
    const agent = await createToken(
      householdDatabase(newClient(), 'a'),
      { id: 'sam', email: 'sam@example.com' },
      'Agent',
      ['read', 'write'],
    )
    for (const token of [
      null,
      'nonsense',
      `bgp_${'x'.repeat(43)}`,
      agent.token,
    ]) {
      const res = await get(token, 'overview')
      expect(res.status).toBe(401)
      expect(await res.text()).not.toContain('Corner')
    }
    expect((await get(sam, 'overview')).status).toBe(200)
  })

  it('works nowhere else: not for Agents, not for uploads', async () => {
    const headers = { authorization: `Bearer ${sam}` }
    const init = { method: 'POST', headers, body: '{}' }
    expect((await serveMcp(new Request(`${BASE}/mcp`, init), env)).status).toBe(
      401,
    )
    expect(
      (await serveUpload(new Request(`${BASE}${UPLOAD_PATH}`, init), env))
        .status,
    ).toBe(401)
    expect(await db.select().from(apiTokens)).toEqual([])
  })

  it('refuses a page on another site', async () => {
    const res = await get(sam, 'overview', { origin: 'https://evil.example' })
    expect(res.status).toBe(403)
  })

  it('stops at once when signed out, removed or no longer admitted', async () => {
    await serveApiV1(
      new Request(`${BASE}/api/v1/me/device`, {
        method: 'DELETE',
        headers: { authorization: `Bearer ${riley}` },
      }),
      env,
    )
    expect((await get(riley, 'overview')).status).toBe(401)
    expect((await get(sam, 'overview')).status).toBe(200)

    await db
      .delete(householdMembers)
      .where(eq(householdMembers.memberId, 'sam'))
    const removed = await get(sam, 'overview')
    expect(removed.status).toBe(403)
    expect(await removed.text()).not.toContain('Corner')

    await db
      .update(user)
      .set({ emailVerified: false })
      .where(eq(user.id, 'bob'))
    expect((await get(bob, 'overview')).status).toBe(401)
  })

  it('tells someone with no Household so, and nothing else', async () => {
    const token = await createDevice(db, {
      id: 'd-new',
      memberId: 'new',
      name: 'iPhone',
    })
    expect(await read(token, 'me')).toEqual({
      name: 'new',
      email: 'new@example.com',
      household: null,
      joins: true,
      starts: true,
    })
    const res = await get(token, 'overview')
    expect(res.status).toBe(403)
    expect(((await res.json()) as Failure).error.code).toBe('no_household')
  })

  it('keeps five phones, signing out the one used longest ago', async () => {
    for (let i = 1; i <= MAX_DEVICES; i++) {
      vi.setSystemTime(NOW.getTime() + i * 1000)
      await createDevice(db, {
        id: `more-${i}`,
        memberId: 'sam',
        name: 'iPhone',
      })
    }
    expect((await get(sam, 'me')).status).toBe(401)
    expect((await get(riley, 'me')).status).toBe(200)
  })

  it('can’t sign out someone else’s phone', async () => {
    await revokeDevice(db, 'bob', 'd-sam')
    expect((await get(sam, 'me')).status).toBe(200)
  })
})

describe('one Household can’t reach another', () => {
  it('reads only its own', async () => {
    for (const path of [
      'overview',
      'purchases',
      'sort',
      'overview?month=2026-11',
      'overview?lens=%7B%22max%22%3A5000%7D',
      'spending?period=month',
      'spending?period=12',
      'category?name=Uncategorized',
      'filters?q=corner',
    ]) {
      const text = await (await get(sam, path)).text()
      expect(text, path).toContain('Corner a')
      expect(text, path).not.toContain('Corner b')
    }
  })

  it('changes only its own, though ids are the same', async () => {
    const other = householdDatabase(newClient(), 'b')
    const before = await loadLedger(other)
    const tag = (await get(bob, 'changes')).headers.get('etag')
    await post(sam, 'purchases/move', { id: 't1', category: 'Kids', was: null })
    await post(sam, 'purchases/note', { id: 't1', note: 'Ours', was: null })
    await post(sam, 'stores/always', {
      store: 'Corner b',
      category: 'Kids',
      was: null,
    })
    await post(sam, 'stores/always', {
      store: 'Corner a',
      category: null,
      was: null,
      restore: { ids: ['t1', 't2', 't3'], category: 'Kids' },
    })
    expect(await loadLedger(other)).toEqual(before)
    // Nor does it hear that anything happened.
    expect((await get(bob, 'changes')).headers.get('etag')).toBe(tag)
  })

  it('takes no Household from the request', async () => {
    const text = await (
      await get(sam, 'purchases?household=b&householdId=b')
    ).text()
    expect(text).not.toContain('Corner b')
    const res = await post(sam, 'purchases/move', {
      id: 't1',
      category: 'Kids',
      was: null,
      householdId: 'b',
    })
    expect(res.status).toBe(200)
    expect((await purchase(bob, 't1')).move).toBeNull()
  })
})

describe('who’s in the Household', () => {
  const phone = (memberId: string) =>
    createDevice(db, { id: `d-${memberId}`, memberId, name: 'iPhone' })
  const invite = async (email: string) => {
    const res = await post(sam, 'household/invite', { email })
    const { link, household } = (await res.json()) as {
      link: string
      household: HouseholdView
    }
    expect(link).toMatch(/^https:\/\/budgy\.test\/join\/[\w-]{43}$/)
    return { token: link.slice(-43), household }
  }

  it('is joined once, by the person invited, and by nobody else', async () => {
    const fresh = await phone('new')
    const { token, household } = await invite(' New@Example.com ')
    expect(household.invites.map((i) => i.email)).toEqual(['new@example.com'])
    // The link isn't said again.
    expect(await (await get(sam, 'household')).text()).not.toContain(token)

    // Another person, signed in, learns nothing: not even whose it is.
    for (const path of ['join/look', 'join']) {
      const res = await post(bob, path, { token })
      expect(res.status).toBe(400)
      expect(await res.text()).not.toContain('"A"')
    }
    const look = await post(fresh, 'join/look', { token })
    expect(await look.json()).toEqual({ name: 'A' })
    expect((await get(fresh, 'overview')).status).toBe(403)

    expect((await post(fresh, 'join', { token })).status).toBe(200)
    expect(await (await get(fresh, 'overview')).text()).toContain('Corner a')
    expect((await post(fresh, 'join', { token })).status).toBe(400)
    const view = await read<HouseholdView>(sam, 'household')
    expect(view.members).toHaveLength(3)
    expect(view.invites).toEqual([])
  })

  it('isn’t joined with a link that’s old, taken back or made up', async () => {
    const fresh = await phone('new')
    const { token, household } = await invite('new@example.com')
    await post(sam, 'household/uninvite', { id: household.invites[0].id })
    expect((await post(fresh, 'join', { token })).status).toBe(400)
    const late = await invite('new@example.com')
    vi.setSystemTime(NOW.getTime() + 8 * 86_400_000)
    expect((await post(fresh, 'join', { token: late.token })).status).toBe(400)
    expect((await post(fresh, 'join', { token: 'x' })).status).toBe(400)
    expect((await get(fresh, 'overview')).status).toBe(403)
  })

  it('leaves someone in a Household where they are', async () => {
    const { token } = await invite('bob@example.com')
    expect((await post(bob, 'join', { token })).status).toBe(400)
    const { household } = await read<{ household: { id: string } }>(bob, 'me')
    expect(household.id).toBe('b')
  })

  it('is the owner’s to change, and only their own Household’s', async () => {
    const { household } = await invite('new@example.com')
    const before = await read(sam, 'household')
    const all: Array<[string, unknown]> = [
      ['household/invite', { email: 'other@example.com' }],
      ['household/uninvite', { id: household.invites[0].id }],
      ['household/remove', { member: 'sam' }],
      ['household/owner', { member: 'riley' }],
    ]
    for (const [path, sent] of all)
      expect((await post(riley, path, sent)).status, path).toBe(400)
    await post(bob, 'household/uninvite', { id: household.invites[0].id })
    for (const path of ['household/remove', 'household/owner'])
      expect((await post(bob, path, { member: 'riley' })).status).toBe(400)
    expect(await read(sam, 'household')).toEqual(before)
    // Nor is someone invited told to the others.
    expect((await read<HouseholdView>(riley, 'household')).invites).toEqual([])
  })

  it('stops a removed person’s phone at once, and can be handed over', async () => {
    const handed = await post(sam, 'household/owner', { member: 'riley' })
    expect(((await handed.json()) as HouseholdView).manage).toBe(false)
    expect((await post(sam, 'household/remove', { member: 'riley' })).status)
      // No longer the owner.
      .toBe(400)
    const res = await post(riley, 'household/remove', { member: 'sam' })
    expect(((await res.json()) as HouseholdView).members).toHaveLength(1)
    for (const path of ['overview', 'purchases', 'household', 'changes']) {
      const gone = await get(sam, path)
      expect(gone.status, path).toBe(403)
      expect(await gone.text()).not.toContain('Corner')
    }
  })
})

describe('reads', () => {
  it('match the web’s own model to the cent, on the Household’s day', async () => {
    const scope = householdDatabase(newClient(), 'a')
    const book = buildBook(await loadLedger(scope), '2026-12-18')
    const web = monthView(
      book.ix,
      '2026-12',
      '2026-12-18',
      null,
      book.occurrences,
    )
    const got = await read<OverviewView>(sam, 'overview')
    expect(got.everyday.spent).toBe(web.totals.spent)
    expect(got.categories.map((c) => [c.name, c.spent])).toEqual(
      web.everyday.map((c) => [c.name, c.spent]),
    )
    expect(got.today).toBe('2026-12-18')
    // It's already tomorrow in Auckland.
    expect((await read<OverviewView>(bob, 'overview')).today).toBe('2026-12-19')
  })

  it('say everything Overview’s charts do, each adding up to the month', async () => {
    const scope = householdDatabase(newClient(), 'a')
    await savePlannedExpense(
      scope,
      {
        id: 'pe_water1',
        name: 'Water',
        category: 'Utilities',
        store: 'Water Co',
        amount: 4000,
        cadence: 'monthly',
        anchor: '2026-12-22',
        active: true,
      },
      null,
    )
    await saveTarget(
      scope,
      { category: 'Shopping', startsMonth: '2026-01', amount: 31000 },
      null,
    )
    const got = await read<OverviewView>(sam, 'overview')
    const book = buildBook(await loadLedger(scope), '2026-12-18')
    const view = monthView(
      book.ix,
      '2026-12',
      '2026-12-18',
      null,
      book.occurrences,
    )
    const { spent } = got.everyday
    const pace = monthPace(book.ix, view, '2026-12-18', book.occurrences)
    expect(got.pace).toMatchObject({
      total: pace.total,
      overPace: pace.overPace,
      target: 31000,
      months: 1,
      low: pace.usual!.map((u) => u.low),
      high: pace.usual!.map((u) => u.high),
      levels: spendLevels(pace.daily),
    })
    // The web's rings, in the web's colors.
    const rings = everydayRings(view, MIX_COLORS.length)
    expect(got.rings.total).toBe(spent)
    expect(got.rings.slices.map((s) => [s.name, s.value])).toEqual(
      rings.slices.map((s) => [s.name, s.value]),
    )
    expect(got.rings.slices.map((s) => s.color)).toContain(MIX_COLORS[0])
    // Down to the purchases: Stores add up to their Category, and no
    // purchase is in two.
    for (const c of got.categories)
      expect(c.stores.reduce((n, s) => n + s.amount, 0)).toBe(c.spent)
    const ids = got.categories.flatMap((c) => c.stores.flatMap((s) => s.ids))
    expect(ids.sort()).toEqual(['t1', 't3', 't4'])
    expect(
      got.flow.links
        .filter((l) => l.from === 'everyday')
        .reduce((n, l) => n + l.value, 0),
    ).toBe(spent)
    expect(got.due).toEqual([
      {
        plan: 'pe_water1',
        name: 'Water',
        category: 'Utilities',
        due: '2026-12-22',
        amount: 4000,
        paid: null,
      },
    ])
  })

  it('narrow Overview and Spending to a Lens, as the web does', async () => {
    const lens = encodeURIComponent(JSON.stringify({ stores: ['Books a'] }))
    const month = await read<OverviewView>(sam, `overview?lens=${lens}`)
    expect(month.everyday.spent).toBe(3049)
    expect(month.pay).toBeNull()
    expect(month.comingUp).toEqual([])
    const got = await read<SpendingView>(
      sam,
      `spending?period=month&lens=${lens}`,
    )
    expect(got).toMatchObject({
      months: ['2026-12'],
      count: 2,
      amount: 3049,
      totals: { total: 4283, selected: 3049 },
      stores: [{ store: 'Books a', amount: 3049, purchases: 2 }],
    })
    // Each Account's whole, and what of it the Lens finds.
    expect(got.sources.reduce((n, x) => n + x.part, 0)).toBe(3049)
    expect(got.sources.reduce((n, x) => n + x.amount, 0)).toBe(4283)
    expect(got.sources.every((x) => x.part > 0 === x.selected)).toBe(true)
    expect(got.trend.map((m) => [m.month, m.total, m.selected])).toEqual([
      ['2026-11', 1000, 0],
      ['2026-12', 4283, 3049],
    ])
    // Whole months only, this one not among them: it says there are others.
    expect(
      await read<SpendingView>(sam, `spending?lens=${lens}`),
    ).toMatchObject({
      months: ['2026-09', '2026-10', '2026-11'],
      count: 0,
      elsewhere: 2,
    })
  })

  it('read what’s typed as filters', async () => {
    const q = encodeURIComponent('books over 10 last month zzz')
    expect(await read(sam, `filters?q=${q}`)).toMatchObject({
      lens: {
        stores: ['Books a'],
        min: 1000,
        from: '2026-11-01',
        to: '2026-11-30',
      },
      rest: ['zzz'],
    })
  })

  it('list a Category’s Stores, and what each one’s rule says', async () => {
    await saveStoreRule(
      householdDatabase(newClient(), 'a'),
      { sourceCategory: '*', store: 'Corner a', category: 'Kids', tag: 'nice' },
      null,
    )
    expect(await read(sam, 'category?name=Kids')).toEqual({
      name: 'Kids',
      months: 1,
      moved: 0,
      stores: [
        {
          store: 'Corner a',
          source: 'Uncategorized',
          amount: 1000,
          purchases: 1,
          rule: null,
          tag: 'nice',
        },
      ],
    })
    expect(await read(bob, 'category?name=Kids')).toMatchObject({ stores: [] })
  })

  /**
   * A phone holding the newest tag asks for nothing more. So when a read is
   * added or grows, the tag must move: raise VIEWS in v1.ts with this.
   */
  it('move the tag when there’s more to read', async () => {
    const shape = Object.fromEntries(
      await Promise.all(
        ['overview', 'sort', 'rules', 'plan', 'lenses', 'accounts'].map(
          async (path) => [
            path,
            Object.keys(await read<object>(sam, path))
              .sort()
              .join(' '),
          ],
        ),
      ),
    )
    const views = (await get(sam, 'changes')).headers.get('etag')!
    expect({ views: views.replace(/^W\/"/, '').split('.')[0], ...shape })
      .toMatchInlineSnapshot(`
        {
          "accounts": "accounts baseline closed duplicates groups labels moneyIn owners parts time today worth",
          "lenses": "lenses",
          "overview": "behind bills categories comingUp due everyday flow housing month months pace pay paydays people person rings stores toSort today",
          "plan": "bills byCadence byMonth categories forecast month months pay setAside spans suggestions targets today",
          "rules": "rules suggestions",
          "sort": "categories stores today",
          "views": "3",
        }
      `)
  })

  it('tags every read alike, whether or not it is compressed on the way', async () => {
    const reads = ['changes', 'overview', 'sort', 'rules', 'plan', 'lenses']
    const tags = await Promise.all(
      reads.map(async (r) => (await get(sam, r)).headers.get('etag')!),
    )
    expect(new Set(tags).size).toBe(1)
    // A strong one would be weakened by Cloudflare on the large ones only.
    expect(tags[0]).toMatch(/^W\/"/)
    for (const sent of [tags[0]!, tags[0]!.slice(2)])
      expect(
        (await get(sam, 'changes', { 'if-none-match': sent })).status,
      ).toBe(304)
  })

  it('answers 304 until something changes, whoever changes it', async () => {
    const etag = (await get(sam, 'overview')).headers.get('etag')!
    const again = () => get(sam, 'overview', { 'if-none-match': etag })
    expect((await again()).status).toBe(304)
    // From the web, an Agent or a bank sync: none of them know about phones.
    await moveTransaction(householdDatabase(newClient(), 'a'), 't1', 'Kids')
    expect((await again()).status).toBe(200)
  })

  it('is new at midnight', async () => {
    const etag = (await get(sam, 'changes')).headers.get('etag')!
    vi.setSystemTime(new Date('2026-12-19T06:00:00Z'))
    expect((await get(sam, 'changes', { 'if-none-match': etag })).status).toBe(
      200,
    )
  })

  it('pages through every purchase once', async () => {
    const seen: Array<string> = []
    let after = ''
    for (;;) {
      const page = await read<PurchasesView>(sam, `purchases?limit=3${after}`)
      seen.push(...page.items.map((p) => p.id))
      if (!page.next) break
      after = `&after=${page.next}`
    }
    expect(seen.sort()).toEqual(['t1', 't2', 't3', 't4'])
  })

  it('refuses what it can’t read', async () => {
    for (const path of [
      'overview?month=2026-13',
      'purchases?lens=[',
      'purchases?limit=0',
      'overview?lens=[',
      'spending?period=5',
      'spending?month=2026-13',
      'category',
    ])
      expect((await get(sam, path)).status, path).toBe(400)
    expect((await get(sam, 'nope')).status).toBe(404)
    expect((await post(sam, 'purchases/move', { id: 't1' })).status).toBe(400)
  })
})

describe('two Members at once', () => {
  it('saves the first Move and tells the second', async () => {
    const first = await post(sam, 'purchases/move', {
      id: 't1',
      category: 'Kids',
      was: null,
    })
    expect(first.status).toBe(200)
    const second = await post(riley, 'purchases/move', {
      id: 't1',
      category: 'Dining',
      was: null,
    })
    expect(second.status).toBe(409)
    expect(((await second.json()) as Failure).error).toMatchObject({
      code: 'changed',
      now: 'Kids',
    })
    expect((await purchase(riley, 't1')).category).toBe('Kids')
    // "Use Dining", having now seen Kids.
    expect(
      (
        await post(riley, 'purchases/move', {
          id: 't1',
          category: 'Dining',
          was: 'Kids',
        })
      ).status,
    ).toBe(200)
    expect((await purchase(sam, 't1')).category).toBe('Dining')
  })

  it('takes the same change twice: agreeing, or a retry after a lost answer', async () => {
    const move = { id: 't1', category: 'Kids', was: null }
    for (const token of [sam, riley, sam])
      expect((await post(token, 'purchases/move', move)).status).toBe(200)
  })

  it('does the same for notes and for "Always"', async () => {
    await post(sam, 'purchases/note', { id: 't1', note: 'Gift', was: null })
    const note = await post(riley, 'purchases/note', {
      id: 't1',
      note: 'Snacks',
      was: null,
    })
    expect(note.status).toBe(409)
    expect((await purchase(riley, 't1')).note).toBe('Gift')

    await post(sam, 'stores/always', {
      store: 'Corner a',
      category: 'Kids',
      was: null,
    })
    const always = await post(riley, 'stores/always', {
      store: 'corner A',
      category: 'Dining',
      was: null,
    })
    expect(always.status).toBe(409)
    expect((await purchase(riley, 't1')).category).toBe('Kids')
  })

  it('does the same for the web’s Targets and Planned Expenses', async () => {
    const a = householdDatabase(newClient(), 'a')
    const target = (amount: number | null, was?: number | null) =>
      saveTarget(a, { category: 'Kids', startsMonth: '2026-12', amount }, was)
    await target(5000, null)
    await expect(target(6000, null)).rejects.toThrow('just set Kids to $50.00')
    await target(6000, 5000)
    await expect(target(null, 5000)).rejects.toThrow('Someone else')
    await target(null, 6000)
    await expect(target(7000, 6000)).rejects.toThrow('just removed')

    const plan: Plan = {
      id: 'pe_abcdef',
      name: 'Camp',
      category: 'Kids',
      store: null,
      amount: 100,
      cadence: 'monthly',
      anchor: '2026-12-20',
      active: true,
    }
    await savePlannedExpense(a, plan, null)
    await savePlannedExpense(a, { ...plan, amount: 200 }, plan)
    await expect(
      savePlannedExpense(a, { ...plan, active: false }, plan),
    ).rejects.toThrow('just changed Camp')
    expect((await loadLedger(a)).plans).toEqual([{ ...plan, amount: 200 }])
  })

  it('says when the purchase is gone', async () => {
    const res = await post(sam, 'purchases/move', {
      id: 'gone',
      category: 'Kids',
      was: null,
    })
    expect(res.status).toBe(400)
  })
})

describe('changes', () => {
  it('answer a Move with its row, its month and the new totals', async () => {
    const res = await post(sam, 'purchases/move', {
      id: 't2',
      category: 'Kids',
      was: null,
    })
    const got = (await res.json()) as Changed
    expect(got.purchases).toMatchObject([
      { id: 't2', category: 'Kids', move: 'Kids' },
    ])
    expect(got.overviews.map((o) => o.month).sort()).toEqual([
      '2026-11',
      '2026-12',
    ])
    for (const o of got.overviews) {
      const fresh = await read<OverviewView>(riley, `overview?month=${o.month}`)
      expect(fresh).toEqual(o)
    }
    expect((await get(sam, 'changes')).headers.get('etag')).toBe(got.tag)
  })

  it('sort a Store with one request, and undo it exactly', async () => {
    const a = householdDatabase(newClient(), 'a')
    // One of them had already been Moved there by hand, one elsewhere.
    await moveTransaction(a, 't1', 'Kids')
    const before = await loadLedger(a)
    const done = (await (
      await post(sam, 'stores/always', {
        store: 'Corner a',
        category: 'Kids',
        was: null,
      })
    ).json()) as Changed
    expect(done.undo).toEqual({ was: null, cleared: ['t1'] })
    expect(done.purchases.map((p) => p.category)).toEqual(['Kids', 'Kids'])
    expect(done.purchases[0]!.rule).toBe('Kids')
    expect(done.sort.stores.map((s) => s.store)).toEqual(['Books a'])
    const undone = await post(sam, 'stores/always', {
      store: 'Corner a',
      category: done.undo!.was,
      was: 'Kids',
      restore: { ids: done.undo!.cleared, category: 'Kids' },
    })
    expect(undone.status).toBe(200)
    expect({ ...(await loadLedger(a)), categories: [] }).toEqual({
      ...before,
      categories: [],
    })
  })

  it('"Always" doesn’t undo the Move it began with', async () => {
    const a = householdDatabase(newClient(), 'a')
    // The Store has a rule for one bank Category, which wins over "Always".
    await saveStoreRule(a, {
      sourceCategory: 'Shopping',
      store: 'Books a',
      category: 'Hobbies',
    })
    await post(sam, 'purchases/move', { id: 't4', category: 'Kids', was: null })
    await post(sam, 'stores/always', {
      store: 'Books a',
      category: 'Kids',
      was: null,
    })
    const { ix } = buildBook(await loadLedger(a), '2026-12-18')
    expect(
      ix.ledger.txns
        .filter((t) => t.store === 'Books a')
        .map((t) => categoryOf(ix, t)),
    ).toEqual(['Kids', 'Kids'])
  })

  it('keeps one rule for a Store however it’s written', async () => {
    const a = householdDatabase(newClient(), 'a')
    await saveStoreRule(a, {
      sourceCategory: '*',
      store: 'CORNER A',
      category: 'Kids',
    })
    await post(sam, 'stores/always', {
      store: 'Corner a',
      category: 'Dining',
      was: 'Kids',
    })
    expect(
      await db
        .select()
        .from(storeRules)
        .where(and(eq(storeRules.householdId, 'a'))),
    ).toMatchObject([{ store: 'CORNER A', category: 'Dining' }])
  })

  it('manage rules: what each covers, changed, removed and suggested', async () => {
    const rules = () => read<RulesView>(sam, 'rules')
    expect(await rules()).toEqual({ rules: [], suggestions: [] })
    await post(sam, 'purchases/move', { id: 't1', category: 'Kids', was: null })
    await post(sam, 'purchases/move', { id: 't2', category: 'Kids', was: null })
    const [suggested] = (await rules()).suggestions
    expect(suggested).toMatchObject({ store: 'Corner a', category: 'Kids' })

    const put = (category: string | null, was: string | null, who = sam) =>
      post(who, 'rules/save', {
        store: 'Corner a',
        source: null,
        category,
        was,
      })
    const made = (await (await put('Kids', null)).json()) as Changed & {
      rules: RulesView
    }
    expect(made.rules).toEqual(await rules())
    expect(made.rules.suggestions).toEqual([])
    expect(made.rules.rules).toMatchObject([
      { store: 'Corner a', source: null, category: 'Kids', tag: null },
    ])
    expect(made.rules.rules[0]!.purchases).toBe(made.purchases.length)

    // Riley had it as no rule at all; Bob's Household has none of it.
    expect((await put('Dining', null, riley)).status).toBe(409)
    expect(await read<RulesView>(bob, 'rules')).toEqual({
      rules: [],
      suggestions: [],
    })
    await put('Pets', null, bob)
    await post(bob, 'rules/dismiss', { store: 'Corner a', category: 'Kids' })
    expect((await rules()).rules).toEqual(made.rules.rules)

    // Removed, and then exactly back: its Tag, and the Moves it had cleared.
    const a = householdDatabase(newClient(), 'a')
    await saveStoreRule(a, {
      sourceCategory: '*',
      store: 'Corner a',
      tag: 'need',
    })
    await put(null, 'Kids')
    expect((await rules()).rules).toEqual([])
    await post(sam, 'rules/save', {
      store: 'Corner a',
      source: null,
      category: 'Kids',
      tag: 'need',
      was: null,
    })
    expect((await rules()).rules).toMatchObject([
      { category: 'Kids', tag: 'need' },
    ])
    await post(sam, 'rules/save', {
      store: 'Corner a',
      source: null,
      category: null,
      was: 'Kids',
      restore: { ids: ['t1', 't2'], category: 'Kids' },
    })
    expect((await purchase(sam, 't1')).move).toBe('Kids')
  })

  it('plan: Targets, Categories, bills and pay, each only as it was seen', async () => {
    const plan = (who = sam) => read<PlanView>(who, 'plan')
    const before = { a: await plan(), b: await plan(bob) }
    const category = async (name: string, who = sam) =>
      (await plan(who)).categories.find((c) => c.name === name)

    // A Target: both set one at once, and the second is told.
    const target = (amount: number | null, was: number | null, who = sam) =>
      post(who, 'targets/save', {
        category: 'Kids',
        startsMonth: before.a.month,
        amount,
        was,
      })
    const set = (await (await target(9000, null)).json()) as Changed & {
      plan: PlanView
    }
    expect(set.plan).toEqual(await plan(riley))
    expect(set.plan.targets).toBe(before.a.targets + 9000)
    const lost = await target(5000, null, riley)
    expect(lost.status).toBe(409)
    expect(((await lost.json()) as Failure).error.now).toBe(9000)
    expect((await category('Kids'))!.target).toBe(9000)
    expect((await target(null, 9000)).status).toBe(200)

    // A Category: made, changed, renamed, hidden, deleted.
    const kind = (tag: string, was: unknown, who = sam) =>
      post(who, 'categories/save', {
        name: 'Hobbies',
        tag,
        group: 'everyday',
        was,
      })
    expect((await kind('nice', null)).status).toBe(200)
    expect(
      (await kind('need', { tag: 'nice', group: 'everyday' })).status,
    ).toBe(200)
    expect(
      (await kind('fluff', { tag: 'nice', group: 'everyday' }, riley)).status,
    ).toBe(409)
    await post(sam, 'categories/rename', { from: 'Hobbies', to: 'Crafts' })
    await post(sam, 'categories/hide', { name: 'Crafts', hidden: true })
    expect(await category('Hobbies')).toBeUndefined()
    expect(await category('Crafts')).toMatchObject({
      tag: 'need',
      hidden: true,
      unused: true,
    })
    expect(
      (await post(bob, 'categories/delete', { name: 'Crafts' })).status,
    ).toBe(400)
    await post(sam, 'categories/delete', { name: 'Crafts' })
    expect(await category('Crafts')).toBeUndefined()

    // A bill and a paycheck: added, changed by two at once, removed.
    const bill = {
      id: 'pe_abc123',
      name: 'Insurance',
      category: 'Kids',
      store: null,
      amount: 60000,
      cadence: 'semiannual',
      anchor: '2027-03-01',
      active: true,
    }
    const pay = {
      id: 'ps_abc123',
      name: 'Sam',
      amount: 200000,
      cadence: 'biweekly',
      anchor: '2026-12-04',
      secondDay: null,
    }
    await post(sam, 'bills/save', { ...bill, was: null })
    await post(sam, 'pay/save', { pay, was: null })
    const made = await plan()
    expect(made.setAside).toBe(10000)
    expect(made.bills[0]!.plan).toEqual(bill)
    expect(made.pay.schedules[0]!.schedule).toEqual(pay)
    await post(sam, 'bills/save', { ...bill, amount: 66000, was: bill })
    await post(sam, 'pay/save', { pay: { ...pay, amount: 1 }, was: pay })
    for (const [path, sent] of [
      ['bills/save', { ...bill, active: false, was: bill }],
      ['bills/delete', { was: bill }],
      ['pay/save', { pay: { ...pay, amount: 2 }, was: pay }],
      ['pay/delete', { was: pay }],
    ] as const)
      expect((await post(riley, path, sent)).status, path).toBe(409)
    const kept = await plan()
    expect(kept.bills[0]!.plan).toEqual({ ...bill, amount: 66000 })
    expect(kept.pay.schedules[0]!.schedule).toEqual({ ...pay, amount: 1 })

    // None of it is the other Household's, nor theirs to touch.
    expect(await plan(bob)).toEqual(before.b)
    await post(bob, 'bills/delete', { was: { ...bill, amount: 66000 } })
    await post(bob, 'pay/delete', { was: { ...pay, amount: 1 } })
    expect(await plan()).toEqual(kept)

    await post(sam, 'bills/delete', { was: { ...bill, amount: 66000 } })
    await post(sam, 'pay/delete', { was: { ...pay, amount: 1 } })
    const done = await plan()
    expect([done.bills, done.pay]).toEqual([before.a.bills, before.a.pay])
  })

  it('accounts: balances, labels and net worth, each only as it was seen', async () => {
    const view = (who = sam) => read<AccountsView>(who, 'accounts')
    const one = async (name: string, who = sam) =>
      (await view(who)).accounts.find((a) => a.name === name)
    const bobs = await view(bob)
    const ok = async (path: string, sent: unknown, who = sam) => {
      const res = await post(who, path, sent)
      expect(res.status, `${path} ${await res.clone().text()}`).toBe(200)
      return (await res.json()) as Changed & { accounts: AccountsView }
    }
    const refused = async (
      status: number,
      path: string,
      sent: unknown,
      who = riley,
    ) => expect((await post(who, path, sent)).status, path).toBe(status)
    const savings = {
      owner: 'Joint',
      kind: 'savings',
      institution: null,
      closed: false,
      securedBy: null,
      label: null,
      displayName: null,
    }
    const card = { ...savings, kind: 'credit' }

    // Added with its first Balance; a retry is the same again.
    const add = {
      name: 'Savings',
      account: savings,
      was: null,
      balance: { date: '2026-12-01', amount: 100000, was: null },
    }
    await ok('accounts/save', add)
    await ok('accounts/save', add)
    await ok('accounts/save', {
      name: 'Visa',
      account: card,
      was: null,
      balance: { date: '2026-12-01', amount: 20000, was: null },
    })
    await refused(400, 'accounts/save', { ...add, account: card })

    // Balances: what's held less what's owed, as the web has it.
    const day = { account: 'Savings', date: '2026-12-18' }
    const now = await ok('balances/save', { ...day, amount: 150000, was: null })
    expect(now.accounts).toEqual(await view(riley))
    const a = householdDatabase(newClient(), 'a')
    const ledger = await loadLedger(a)
    expect(now.accounts.worth).toEqual(netWorth(ledger))
    expect(now.accounts.worth).toEqual({
      assets: 150000,
      debts: 20000,
      net: 130000,
    })
    expect(now.accounts.baseline).toMatchObject({
      date: '2026-12-01',
      auto: true,
      change: 50000,
    })
    expect(now.accounts.time.net.at(-1)).toBe(130000)
    expect(now.accounts.time.debts.at(-1)).toBe(20000)
    await refused(409, 'balances/save', { ...day, amount: 1, was: null })
    await refused(409, 'balances/save', { ...day, amount: null, was: 7 })
    await refused(409, 'balances/save', {
      ...day,
      account: 'Nope',
      amount: 1,
      was: null,
    })
    await ok('balances/save', { ...day, amount: null, was: 150000 })
    expect((await one('Savings'))!.balance).toBe(100000)

    // A label: made and given at once, renamed, recoloured by two, removed.
    const kid = { name: 'Addie', color: 'teal' }
    await ok('labels/save', {
      label: kid,
      was: null,
      accounts: [{ name: 'Savings', displayName: 'Rainy day' }],
    })
    await ok('labels/save', { label: { ...kid, name: 'Ada' }, was: kid })
    await refused(409, 'labels/save', {
      label: { ...kid, color: 'red' },
      was: kid,
    })
    expect(await one('Savings')).toMatchObject({
      label: 'Ada',
      displayName: 'Rainy day',
    })
    const labelled = { ...savings, label: 'Ada', displayName: 'Rainy day' }

    // Changed by two at once, then closed with its last Balance.
    await refused(409, 'accounts/save', {
      name: 'Savings',
      account: { ...savings, owner: 'Riley' },
      was: savings,
    })
    const closed = { ...labelled, closed: true }
    await ok('accounts/save', {
      name: 'Savings',
      account: closed,
      was: labelled,
      balance: { ...day, account: undefined, amount: 0, was: null },
    })
    const after = await view()
    expect(after.closed).toEqual(['Savings'])
    expect(after.worth.net).toBe(-20000)

    // Where net worth starts.
    await ok('worth/start', { date: '2026-12-10', was: null })
    await refused(409, 'worth/start', { date: '2026-12-11', was: null })
    expect((await view(riley)).baseline).toMatchObject({
      date: '2026-12-10',
      auto: false,
    })
    await ok('worth/start', { date: null, was: '2026-12-10' })

    // The other Household has none of it, and can't touch or point at it.
    expect(await view(bob)).toEqual(bobs)
    const kept = await view()
    await refused(
      409,
      'balances/save',
      { account: 'Visa', date: '2026-12-01', amount: 1, was: null },
      bob,
    )
    await refused(
      409,
      'balances/save',
      { account: 'Visa', date: '2026-12-01', amount: 1, was: 20000 },
      bob,
    )
    await refused(
      409,
      'accounts/save',
      { name: 'Visa', account: savings, was: card },
      bob,
    )
    await refused(409, 'accounts/delete', { name: 'Visa', was: 20000 }, bob)
    await refused(
      409,
      'labels/save',
      {
        label: { name: 'X', color: 'red' },
        was: { name: 'Ada', color: 'teal' },
      },
      bob,
    )
    await refused(
      400,
      'accounts/save',
      { name: 'Mine', account: { ...card, label: 'Ada' }, was: null },
      bob,
    )
    await ok('labels/delete', { name: 'Ada' }, bob)
    expect(await view()).toEqual(kept)
    expect(await view(bob)).toEqual(bobs)

    // Deleted only as it was seen, without purchases, and not a bank's.
    await ok('labels/delete', { name: 'Ada' })
    expect(await one('Savings')).toMatchObject({
      label: null,
      displayName: 'Rainy day',
    })
    await refused(409, 'accounts/delete', { name: 'Visa', was: 1 })
    sqlite.exec('PRAGMA foreign_keys = OFF')
    await a.insert(bankAccounts).values(
      householdRow(a, {
        connectionId: 'bc',
        providerId: 'x',
        name: 'V',
        institution: 'Bank',
        currency: 'USD',
        account: 'Visa',
      }),
    )
    await refused(400, 'accounts/delete', { name: 'Visa', was: 20000 })
    await a.delete(bankAccounts)
    await ok('accounts/delete', { name: 'Visa', was: 20000 })
    await ok('accounts/save', { ...add, name: 'Card', balance: undefined })
    await refused(400, 'accounts/delete', { name: 'Card', was: null })
    expect((await view()).accounts.map((x) => x.name).sort()).toEqual([
      'Card',
      'Savings',
    ])
  })

  it('money in: filed, undone exactly, and only as it was seen', async () => {
    for (const id of ['a', 'b']) {
      const scope = householdDatabase(newClient(), id)
      await scope.insert(moneyIn).values(
        householdRow(scope, {
          id: 'm1',
          account: 'Card',
          date: '2026-12-09',
          month: '2026-12',
          description: 'VENMO',
          store: 'Venmo',
          amount: 5000,
          use: 'review',
          sourceKey: 'k',
        }),
      )
    }
    const view = (who = sam) => read<AccountsView>(who, 'accounts')
    const before = { a: await view(), b: await view(bob) }
    const spent = await read<OverviewView>(sam, 'overview')
    expect(before.a.moneyIn.toReview).toBe(1)
    const review = { use: 'review', category: null, offset: null, note: null }
    const offset = {
      use: 'offset',
      category: 'Kids',
      offset: 2000,
      note: 'half',
    }
    const file = (filing: unknown, was: unknown, who = sam) =>
      post(who, 'money-in/save', { id: 'm1', filing, was })

    const res = await file(offset, review)
    expect(res.status).toBe(200)
    const done = (await res.json()) as Changed & { accounts: AccountsView }
    expect(done.accounts.moneyIn.items[0]).toMatchObject(offset)
    expect(done.accounts.moneyIn.months[0]).toMatchObject({ offsets: 2000 })
    expect(done.overviews[0]).not.toEqual(spent)
    expect((await file(offset, review, riley)).status).toBe(200)
    expect(
      (await file({ ...review, use: 'income' }, review, riley)).status,
    ).toBe(409)
    expect((await file({ ...offset, offset: 5001 }, offset)).status).toBe(400)
    expect(await view(bob)).toEqual(before.b)

    expect((await file(review, offset)).status).toBe(200)
    expect(await view()).toEqual(before.a)
    expect(await read<OverviewView>(sam, 'overview')).toEqual(spent)
  })

  it('duplicates: merged or both kept, once, and only its own', async () => {
    for (const id of ['a', 'b']) {
      const scope = householdDatabase(newClient(), id)
      await scope
        .insert(transactions)
        .values(
          ['d1', 'd2', 'd3', 'd4'].map((d, i) =>
            householdRow(
              scope,
              buy(d, i < 2 ? 'Gym' : 'Zoo', i < 2 ? 4500 : 7000),
            ),
          ),
        )
    }
    const view = (who = sam) => read<AccountsView>(who, 'accounts')
    const bobs = await view(bob)
    const pairs = (await view()).duplicates
    expect(pairs.map((p) => [p.stays.store, p.amount, p.account])).toEqual([
      ['Gym', 4500, 'Card'],
      ['Zoo', 7000, 'Card'],
    ])
    const ids = (i: number) => ({
      goes: pairs[i]!.goes.id,
      stays: pairs[i]!.stays.id,
    })
    const res = await post(sam, 'duplicates/merge', ids(0))
    expect(res.status).toBe(200)
    const done = (await res.json()) as Changed & {
      accounts: AccountsView
      reread: boolean
    }
    expect(done.reread).toBe(true)
    expect(done.accounts.duplicates).toHaveLength(1)
    expect(await purchase(sam, ids(0).goes)).toBeUndefined()
    // Asked again, nothing more goes.
    expect((await post(riley, 'duplicates/merge', ids(0))).status).toBe(200)
    expect(await purchase(sam, ids(0).stays)).toBeDefined()
    expect((await post(sam, 'duplicates/keep', ids(1))).status).toBe(200)
    expect((await view()).duplicates).toEqual([])
    expect(await purchase(sam, ids(1).goes)).toBeDefined()
    expect(
      (await post(sam, 'duplicates/merge', { goes: 't1', stays: 't3' })).status,
    ).toBe(400)
    expect(await view(bob)).toEqual(bobs)
  })

  it('starting purchases: one Account’s, only as many as were seen', async () => {
    const view = async (who = sam) => await read<AccountsView>(who, 'accounts')
    const bobs = await view(bob)
    const all = await read<PurchasesView>(bob, 'purchases')
    const remove = (was: number) =>
      post(sam, 'accounts/remove-starting', { name: 'Card', was })
    expect((await remove(3)).status).toBe(409)
    expect((await remove(4)).status).toBe(200)
    expect((await remove(4)).status).toBe(200)
    expect((await read<PurchasesView>(sam, 'purchases')).items).toEqual([])
    expect(await view(bob)).toEqual(bobs)
    expect(await read<PurchasesView>(bob, 'purchases')).toEqual(all)
  })

  it('bank categories: filed, and only as they were seen', async () => {
    for (const id of ['a', 'b'])
      await householdDatabase(newClient(), id)
        .update(transactions)
        .set({ bankCategory: 'Restaurants' })
        .where(and(eq(transactions.householdId, id), eq(transactions.id, 't1')))
    interface Names {
      categories: Array<{
        name: string
        means: string | null
        unsorted: number
      }>
    }
    const names = async (who = sam) =>
      (await read<Names>(who, 'bank-categories')).categories
    expect(await names()).toMatchObject([
      { name: 'Restaurants', means: null, unsorted: 1 },
    ])
    const file = (category: string | null, was: string | null, who = sam) =>
      post(who, 'bank-categories/file', { name: 'Restaurants', category, was })
    expect((await file('Eating out', null)).status).toBe(200)
    expect((await purchase(sam, 't1')).category).toBe('Eating out')
    expect((await file('Kids', null, riley)).status).toBe(409)
    expect(await names(bob)).toMatchObject([{ means: null, unsorted: 1 }])
    expect((await purchase(bob, 't1')).category).toBe('Uncategorized')
    expect((await file(null, 'Eating out', riley)).status).toBe(200)
    expect((await purchase(sam, 't1')).category).toBe('Uncategorized')
  })

  it('household: who’s in it, and its setup, only as it was seen', async () => {
    const theirs = await read<HouseholdView>(bob, 'household')
    const was = (await read<HouseholdView>(sam, 'household')).basics
    expect(was).toEqual({
      name: 'A',
      timeZone: 'America/New_York',
      people: was.people,
    })
    const view = await read<HouseholdView>(riley, 'household')
    expect(view.manage).toBe(false)
    expect(view.members.map((m) => [m.id, m.owner, m.you]).sort()).toEqual([
      ['riley', false, true],
      ['sam', true, false],
    ])
    expect(view.phones.map((p) => [p.id, p.here])).toEqual([['d-riley', true]])

    const setup = { name: 'Ours', timeZone: 'Asia/Tokyo', people: ['Kai'] }
    const res = await post(riley, 'household/save', { setup, was })
    expect(res.status).toBe(200)
    // The day is the new zone's at once, and so are the people.
    const changed = (await res.json()) as Changed & { accounts: AccountsView }
    expect(changed.overviews[0].today).toBe('2026-12-19')
    expect(changed.accounts.owners).toEqual(['Joint', 'Kai'])
    expect((await read<HouseholdView>(sam, 'household')).basics).toEqual(setup)

    // A retry agrees; an edit of what was there before is told.
    expect((await post(riley, 'household/save', { setup, was })).status).toBe(
      200,
    )
    const late = await post(sam, 'household/save', {
      setup: { ...was, name: 'Mine' },
      was,
    })
    expect(late.status).toBe(409)
    expect((await read<HouseholdView>(sam, 'household')).basics).toEqual(setup)
    for (const bad of [
      { ...setup, timeZone: 'Mars/Base' },
      { ...setup, name: ' ' },
      { ...setup, people: ['x'.repeat(41)] },
    ])
      expect(
        (await post(sam, 'household/save', { setup: bad, was: setup })).status,
      ).toBe(400)
    expect(await read(bob, 'household')).toEqual(theirs)

    const { zones } = await read<{ zones: Array<{ id: string }> }>(
      sam,
      'household/zones',
    )
    expect(zones.map((z) => z.id)).toContain('Asia/Tokyo')
  })

  it('household: two at once, and the second is told', async () => {
    const { basics: was } = await read<HouseholdView>(sam, 'household')
    const save = (token: string, name: string) =>
      post(token, 'household/save', { setup: { ...was, name }, was })
    const both = await Promise.all([save(sam, 'One'), save(riley, 'Two')])
    expect(both.map((r) => r.status).sort()).toEqual([200, 409])
  })

  it('phones: signs out one of your own, never another’s', async () => {
    await createDevice(db, { id: 'old', memberId: 'sam', name: 'Old iPhone' })
    await post(sam, 'phones/sign-out', { id: 'd-riley' })
    expect((await get(riley, 'me')).status).toBe(200)
    const res = await post(sam, 'phones/sign-out', { id: 'old' })
    const { phones } = (await res.json()) as HouseholdView
    expect(phones.map((p) => p.id)).toEqual(['d-sam'])
  })

  it('saved Lenses: kept, changed and forgotten, only as they were seen', async () => {
    const id = 'ln_abc123'
    const lenses = async (token: string) =>
      (await read<{ lenses: Array<SavedLens> }>(token, 'lenses')).lenses
    const save = (token: string, lens: unknown, was: unknown) =>
      post(token, 'lenses/save', { id, lens, was })
    const books = { name: 'Books', lens: { stores: ['Books a'], min: 1000 } }
    const res = await save(sam, books, null)
    expect(((await res.json()) as { lenses: unknown }).lenses).toEqual([
      { id, ...books },
    ])
    expect(await lenses(riley)).toEqual([{ id, ...books }])
    expect(await lenses(bob)).toEqual([])
    // The same id elsewhere is another Household's own.
    await save(bob, { name: 'Mine', lens: { q: 'x' } }, null)
    expect(await lenses(sam)).toEqual([{ id, ...books }])

    // What it finds is what the web finds, to the cent.
    const found = await read<PurchasesView>(
      sam,
      `purchases?lens=${encodeURIComponent(JSON.stringify(books.lens))}`,
    )
    expect([found.count, found.total]).toEqual([1, 2050])

    const renamed = { ...books, name: 'Reading' }
    expect((await save(riley, renamed, books)).status).toBe(200)
    expect((await save(riley, renamed, books)).status).toBe(200)
    expect((await save(sam, null, books)).status).toBe(409)
    expect(await lenses(sam)).toEqual([{ id, ...renamed }])
    expect((await save(sam, { name: 'None', lens: {} }, renamed)).status).toBe(
      400,
    )
    expect((await save(sam, null, renamed)).status).toBe(200)
    expect(await lenses(riley)).toEqual([])
    const both = await Promise.all([
      save(sam, books, null),
      save(riley, renamed, null),
    ])
    expect(both.map((r) => r.status).sort()).toEqual([200, 409])
  })

  it('stop suggesting a rule once it’s dismissed', async () => {
    await post(sam, 'purchases/move', { id: 't1', category: 'Kids', was: null })
    await post(sam, 'purchases/move', { id: 't2', category: 'Kids', was: null })
    await post(sam, 'rules/dismiss', { store: 'Corner a', category: 'Kids' })
    expect((await read<RulesView>(riley, 'rules')).suggestions).toEqual([])
  })

  it('never puts the database’s own words in an answer', async () => {
    const log = vi.spyOn(console, 'error').mockImplementation(() => {})
    sqlite.exec('DROP TABLE saved_lenses')
    const res = await get(sam, 'overview')
    expect(res.status).toBe(500)
    expect(await res.text()).not.toMatch(/saved_lenses|select/i)
    expect(JSON.stringify(log.mock.calls)).not.toMatch(/saved_lenses|select/i)
  })
})
