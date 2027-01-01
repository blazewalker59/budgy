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
import type { PlanView } from '@/lib/api/planView'
import type {
  OverviewView,
  PurchasesView,
  RulesView,
  SortView,
} from '@/lib/api/views'
import type { Plan } from '@/lib/model/types'
import {
  apiTokens,
  householdMembers,
  households,
  imports,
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
import { buildBook } from '@/lib/model/book'
import { categoryOf } from '@/lib/model/ledger'
import { monthView } from '@/lib/model/month'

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
