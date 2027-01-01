/**
 * Made-up Households of every shape the server can answer for: new, long-lived,
 * nothing set up, everything odd. `bun native/scripts/shapes.ts OUT.json [big]`
 * writes each one's reads, and `cargo test shapes` decodes them as the app does.
 */
import { writeFileSync } from 'node:fs'
import type { MoneyIn } from '@/lib/model/moneyIn'
import type { AccountKind, Ledger, Txn } from '@/lib/model/types'
import {
  PERIODS,
  overviewView,
  purchasesView,
  rulesView,
  sortView,
  spendingView,
} from '@/lib/api/views'
import { accountsView } from '@/lib/api/accountsView'
import { planView } from '@/lib/api/planView'
import { buildBook } from '@/lib/model/book'
import { DEFAULT_CATEGORIES } from '@/lib/model/defaults'
import { addDays, monthRange } from '@/lib/model/dates'

let seed = 7
const rand = () => {
  seed = (Math.imul(seed ^ (seed >>> 15), 1 | seed) + 0x6d2b79f5) | 0
  return ((seed ^ (seed >>> 14)) >>> 0) / 4294967296
}
const int = (a: number, b: number) => Math.floor(a + rand() * (b - a + 1))
const one = <T>(l: ReadonlyArray<T>) => l[int(0, l.length - 1)]!
const maybe = <T>(p: number, x: T) => (rand() < p ? x : null)
const KINDS: Array<AccountKind> = [
  'checking', 'savings', 'credit', 'brokerage', 'retirement', 'education',
  'loan', 'property', 'other',
]
const CATS = DEFAULT_CATEGORIES.map((c) => c.name)

interface Shape {
  name: string
  today: string
  months: number
  perMonth: number
  bare?: boolean
}

function household(h: Shape) {
  const last = h.today.slice(0, 7)
  const accounts = h.bare
    ? []
    : KINDS.flatMap((kind, k) =>
        [0, 1].map((i) => ({
          name: `${kind} ${i}`,
          sourceName: `${kind} ${i}`,
          owner: one(['Joint', 'Sam', 'Riley', 'Théo “T”']),
          kind,
          institution: maybe(0.6, 'Example Bank'),
          closed: i === 1 && k % 2 === 0,
          securedBy: kind === 'loan' && i === 0 ? 'property 0' : null,
          label: maybe(0.3, 'Kids'),
          displayName: maybe(0.2, 'Shown as'),
        })),
      )
  const txns: Array<Txn> = []
  const add = (date: string, store: string, cat: string, amount: number) => {
    if (date > h.today) return
    txns.push({
      id: `t${txns.length}`,
      date,
      month: date.slice(0, 7),
      // One nobody set up is the web's to cope with, and the phone's.
      account: one(['credit 0', 'credit 1', 'checking 0', 'Unknown card']),
      description: maybe(0.9, store.toUpperCase()) ?? '',
      store,
      sourceCategory: cat,
      amount,
      category: maybe(0.15, one(CATS)),
      note: maybe(0.05, 'Émile’s birthday 🎂'),
    })
  }
  for (const m of h.months ? monthRange(last, h.months) : []) {
    for (let i = 0; i < h.perMonth; i++) {
      const date = `${m}-${String(int(1, 28)).padStart(2, '0')}`
      const cat = one([...CATS, 'Groceries', 'Groceries', 'Uncategorized', 'Gone category', 'Transfer'])
      const size = one([int(1, 999), int(1000, 20000), int(20000, 900000)])
      add(date, `Store ${int(0, 60)}`, cat, rand() < 0.06 ? -size : size)
    }
    add(`${m}-03`, 'Lender', 'Mortgage', 210033)
  }
  const ledger: Ledger = {
    categories: DEFAULT_CATEGORIES.map((c, i) => ({ ...c, hidden: !h.bare && i % 7 === 3 })),
    accounts,
    labels: h.bare ? [] : [{ name: 'Kids', color: 'teal' }],
    txns: txns.sort((a, b) => a.date.localeCompare(b.date)),
    pay: h.bare
      ? []
      : (['biweekly', 'semimonthly', 'weekly', 'monthly'] as const).map((cadence, i) => ({
          id: `ps_shape0${i}`, name: `Pay ${i}`, amount: int(1, 300001), cadence,
          anchor: addDays(h.today, -int(0, 40)), secondDay: cadence === 'semimonthly' ? 31 : null,
        })),
    balances: accounts.flatMap((a, i) =>
      i % 5 === 4 ? [] : monthRange(last, Math.max(1, h.months - i)).map((m) => ({
        account: a.name, date: `${m}-01`, amount: int(-5000, 9000000),
      })),
    ),
    lenses: h.bare || h.months < 3 ? [] : [{ id: 'ln_shape01', name: 'Big', lens: { flags: ['big', 'refunds', 'planned', 'uncategorized'], kinds: ['credit', 'other'], tags: ['need', 'fluff'], min: 1, q: 'x' } }],
    rules: h.bare ? [] : [
      { sourceCategory: '*', store: 'Store 1', category: 'Groceries', tag: null },
      { sourceCategory: 'Uncategorized', store: 'Store 2', category: null, tag: 'fluff' },
    ],
    targets: h.bare ? [] : CATS.filter((_, i) => i % 3).map((category, i) => ({ category, startsMonth: i % 2 ? '2020-01' : last, amount: i % 5 ? int(0, 90001) : 0 })),
    plans: h.bare ? [] : (['monthly', 'quarterly', 'semiannual', 'annual', 'once'] as const).map((cadence, i) => ({
      id: `pe_shape0${i}`, name: `Bill ${i}`, category: one(CATS), store: maybe(0.5, `Store ${i}`),
      amount: int(1, 90001), cadence, anchor: addDays(h.today, int(-90, 60)), active: i !== 3,
    })),
    kept: [], dismissed: [], baseline: null,
    setup: { skipped: [], done: [], dismissed: false },
  }
  const moneyIn: Array<MoneyIn> = h.bare ? [] : Array.from({ length: h.perMonth }, (_, i) => {
    const date = addDays(h.today, -i * 3)
    const use = one(['income', 'transfer', 'offset', 'review'] as const)
    return { id: `m${i}`, account: 'checking 0', date, month: date.slice(0, 7), description: 'X', store: 'X', amount: int(1, 500000), use, category: use === 'offset' ? 'Groceries' : null, offset: use === 'offset' ? int(1, 999) : null, note: maybe(0.1, 'x') }
  })
  const book = buildBook(ledger, h.today)
  const owners = ['Joint', 'Sam']
  const shown = [...new Set([last, ...book.months])].sort().slice(-6)
  return {
    name: h.name,
    me: { name: 'Sam', email: 'sam@example.com', household: { id: 'h', name: 'H' }, joins: true },
    overviews: shown.flatMap((month) => [
      overviewView(book, { month, owners }),
      overviewView(book, { month, owners, lens: { people: ['Sam'] } }),
    ]),
    spending: [
      ...PERIODS.map((period) => spendingView(book, { lens: {}, period })),
      spendingView(book, { lens: { flags: ['refunds'] }, period: '12' }),
      spendingView(book, { lens: { q: 'zzz' }, period: 'month' }),
    ],
    sort: sortView(book),
    rules: rulesView(book),
    plan: planView(book),
    accounts: accountsView(book, moneyIn, owners),
    lenses: { lenses: ledger.lenses },
    purchases: purchasesView(book, { lens: {}, limit: 1000 }),
  }
}

const shapes: Array<Shape> = process.argv[3]
  ? [{ name: 'years', today: '2026-12-31', months: 48, perMonth: 150 }]
  : [
      { name: 'new', today: '2026-12-31', months: 0, perMonth: 0, bare: true },
      { name: 'only purchases', today: '2027-01-01', months: 2, perMonth: 6, bare: true },
      { name: 'first of the month', today: '2027-01-01', months: 7, perMonth: 9 },
      { name: 'end of the year', today: '2026-12-31', months: 8, perMonth: 9 },
      { name: 'leap day', today: '2028-02-29', months: 3, perMonth: 9 },
    ]
writeFileSync(process.argv[2]!, `${JSON.stringify(shapes.map(household))}\n`)
