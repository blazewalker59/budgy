/**
 * The iPhone app's demo Household, entirely made up, answered by the real
 * views: `bun scripts/phone-demo.ts <native/src/demo>` writes its JSON. With
 * a day after it, the same Household as if that were today: a new year, a
 * month's first or last day, a leap day.
 */
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import type { MoneyIn, MoneyInUse } from '@/lib/model/moneyIn'
import type { AccountKind, Ledger, Txn } from '@/lib/model/types'
import type { Lens } from '@/lib/model/lens'
import {
  PERIODS,
  categoryView,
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
import { addDays, daysBetween, monthRange } from '@/lib/model/dates'

const TODAY = '2026-12-18'
const NOW = process.argv[3] ?? TODAY
let seed = 20261218
const rand = () => {
  seed = (Math.imul(seed ^ (seed >>> 15), 1 | seed) + 0x6d2b79f5) | 0
  return ((seed ^ (seed >>> 14)) >>> 0) / 4294967296
}
const between = (a: number, b: number) => Math.round(a + rand() * (b - a))

/** Store, Category, account, times a month, from and to in cents. */
const HABITS: Array<[string, string, number, number, number, number]> = [
  ['Greenleaf Market', 'Groceries', 0, 5, 6200, 16800],
  ['Corner Pantry', 'Groceries', 1, 4, 1800, 7400],
  ['Harbor Coffee', 'Drinks & dining', 1, 7, 480, 1450],
  ['Luna Tacos', 'Drinks & dining', 0, 2, 2400, 5800],
  ['Noodle House', 'Drinks & dining', 1, 2, 3100, 7200],
  ['Fuel Stop', 'Auto & transport', 0, 3, 3200, 5600],
  ['Maple Pharmacy', 'Healthcare', 1, 1, 1200, 6400],
  ['Paws & Co', 'Pets', 1, 1, 3800, 8900],
  ['Little Sprouts', 'Kids', 0, 2, 2100, 7600],
  ['Hearth Goods', 'Household', 0, 2, 1900, 9800],
  ['Streamly', 'Subscriptions', 0, 1, 1799, 1799],
  ['Tunebox', 'Subscriptions', 1, 1, 1099, 1099],
  ['Cinema Nine', 'Entertainment', 1, 1, 2600, 5200],
  ['Oak Street Books', 'Shopping', 1, 1, 1500, 5600],
  ['Elm Hardware', 'Household', 0, 1, 2200, 9000],
  ['Garden Lane', 'Household', 0, 1, 1800, 6000],
  ['Bluebird Bakery', 'Drinks & dining', 1, 1, 900, 2600],
  ['City Tickets', 'Entertainment', 1, 1, 4000, 11000],
  ['Trail Outfitters', 'Shopping', 0, 1, 4500, 14000],
  ['Lakeside Mortgage', 'Mortgage', 2, 1, 184500, 184500],
  ['City Water & Light', 'Utilities & phones', 2, 1, 14200, 23800],
  ['Beacon Mobile', 'Utilities & phones', 2, 1, 9600, 9600],
]
const ACCOUNTS = ["Sam's Card", "Riley's Card", 'Joint Checking']
const txns: Array<Txn> = []
const buy = (
  date: string,
  store: string,
  category: string,
  account: number,
  amount: number,
  over: Partial<Txn> = {},
) => {
  if (date > TODAY) return
  txns.push({
    id: `demo${String(txns.length).padStart(5, '0')}`,
    date,
    month: date.slice(0, 7),
    account: ACCOUNTS[account]!,
    description: store.toUpperCase(),
    store,
    sourceCategory: category,
    amount,
    category: null,
    note: null,
    ...over,
  })
}
for (const month of monthRange('2026-12', 12))
  for (const [store, category, account, times, lo, hi] of HABITS)
    for (let i = 0; i < times; i++) {
      const day = category === 'Mortgage' ? 1 : between(1, 28)
      buy(
        `${month}-${String(day).padStart(2, '0')}`,
        store,
        category,
        account,
        between(lo, hi),
      )
    }
buy('2026-09-03', 'Anchor Insurance', 'Insurance', 2, 64200)
buy('2026-12-06', 'Hearth Goods', 'Household', 0, -3450)
// Two that came twice, from the bank and from an export.
for (const [day, store, category, amount] of [
  ['2026-11-21', 'Birch & Co', 'Shopping', 5425],
  ['2026-10-30', 'Parkside Vet', 'Pets', 8800],
] as const) {
  buy(day, store, category, 1, amount)
  buy(day, `${store} 0442`, category, 1, amount, { synced: true })
}
buy('2026-12-12', 'Toy Attic', 'Kids', 1, 6840, { note: 'Gift for Theo' })
const NEW: Array<[string, number, number, number]> = [
  ['Pinecone Outfitters', 17, 1, 12840],
  ['Willow & Thread', 16, 1, 8615],
  ['Brightside Hardware', 15, 0, 6427],
  ['Daily Loaf Bakery', 17, 0, 1875],
  ['Daily Loaf Bakery', 13, 0, 2240],
  ['Skylark Tickets', 14, 1, 9200],
  ['Juniper Garden', 11, 0, 4318],
  ['Blue Door Cleaners', 10, 1, 3650],
]
for (const [store, day, account, amount] of NEW)
  buy(`2026-12-${day}`, store, 'Uncategorized', account, amount)

for (const m of ['01', '07'])
  buy(`2026-${m}-14`, 'Evergreen Pest Control', 'Household', 0, 16500)

/** Stores the bank gave no Category, which a rule puts somewhere. */
const RULES: Record<string, string> = {
  Tunebox: 'Subscriptions',
  'Paws & Co': 'Pets',
  'Elm Hardware': 'Household',
}
for (const t of txns) if (t.store in RULES) t.sourceCategory = 'Uncategorized'
// Moved often enough that a rule is suggested.
for (const t of txns.filter((x) => x.store === 'Oak Street Books').slice(-2))
  t.category = 'Kids'

const T: Record<string, number> = {
  Groceries: 85000,
  'Drinks & dining': 32000,
  'Auto & transport': 18000,
  Household: 16000,
  Kids: 15000,
  Pets: 7500,
  Healthcare: 6000,
  Entertainment: 6000,
  Shopping: 9000,
  Subscriptions: 3000,
}
/** Name, owner, kind, bank, its first Balance, a month's change, and wobble. */
const HOLD: Array<
  [string, string, AccountKind, string, number, number, number]
> = [
  ["Sam's Card", 'Sam', 'credit', 'Northwind Bank', 124000, 2100, 38000],
  ["Riley's Card", 'Riley', 'credit', 'Harbor Card', 88000, 1500, 31000],
  ['Joint Checking', 'Joint', 'checking', 'Northwind Bank', 612000, 9000, 9e4],
  ['Rainy Day', 'Joint', 'savings', 'Northwind Bank', 1420000, 52000, 21000],
  ['Index Fund', 'Joint', 'brokerage', 'Summit Invest', 3810000, 9e4, 14e4],
  ["Sam's 401(k)", 'Sam', 'retirement', 'Summit Invest', 8240000, 13e4, 21e4],
  ["Riley's Roth IRA", 'Riley', 'retirement', 'Summit Invest', 41e5, 6e4, 9e4],
  ['Theo 529', 'Theo', 'education', 'College Fund', 1260000, 27000, 3e4],
  ['Maple Street', 'Joint', 'property', '', 41800000, 12e4, 0],
  ['Home Loan', 'Joint', 'loan', 'Lakeside Mortgage', 28640000, -61000, 0],
]
const balances: Ledger['balances'] = HOLD.flatMap(
  ([account, , , , first, monthly, wobble]) => [
    ...monthRange('2026-12', 12).map((m, i) => ({
      account,
      date: i === 11 ? '2026-12-17' : `${m}-28`,
      amount: Math.round(first + i * monthly + (rand() - 0.5) * wobble),
    })),
  ],
)
const CAME: Array<[number, string, number, MoneyInUse]> = [
  [18, 'Payroll Sam', 238500, 'income'],
  [16, 'Venmo Jordan', 4200, 'review'],
  [14, 'Mobile Deposit', 12500, 'review'],
  [11, 'Payroll Riley', 214000, 'income'],
  [9, 'From Savings', 50000, 'transfer'],
  [4, 'Payroll Sam', 238500, 'income'],
]
const moneyIn: Array<MoneyIn> = ['2026-12', '2026-11', '2026-10'].flatMap(
  (month, k) =>
    CAME.filter((c) => !k || c[3] !== 'review').map(
      ([day, store, amount, use], i) => ({
        id: `mi${k}${i}`,
        account: 'Joint Checking',
        date: `${month}-${String(day).padStart(2, '0')}`,
        month,
        description: store.toUpperCase(),
        store,
        amount,
        use,
        category: null,
        offset: null,
        note: null,
      }),
    ),
)
const ledger: Ledger = {
  categories: [...DEFAULT_CATEGORIES],
  accounts: HOLD.map(([name, owner, kind, institution]) => ({
    name,
    sourceName: name,
    owner,
    kind,
    institution: institution || null,
    closed: false,
    securedBy: kind === 'loan' ? 'Maple Street' : null,
    label: owner === 'Theo' ? 'Theo' : null,
    displayName: owner === 'Theo' ? '529' : null,
  })),
  labels: [{ name: 'Theo', color: 'teal' }],
  txns: txns.sort((a, b) => a.date.localeCompare(b.date)),
  pay: ['Sam', 'Riley'].map((name, i) => ({
    id: `ps_demo${i}`,
    name,
    amount: i ? 214000 : 238500,
    cadence: 'biweekly' as const,
    anchor: i ? '2026-12-11' : '2026-12-04',
    secondDay: null,
  })),
  balances,
  lenses: [],
  rules: Object.entries(RULES).map(([store, category]) => ({
    sourceCategory: '*',
    store,
    category,
    tag: null,
  })),
  targets: Object.entries(T).map(([category, amount]) => ({
    category,
    startsMonth: '2026-01',
    amount,
  })),
  plans: [
    [
      'Car insurance',
      'Insurance',
      'Anchor Insurance',
      64200,
      'semiannual',
      '2027-03-03',
    ],
    ['Streamly', 'Subscriptions', 'Streamly', 1799, 'monthly', '2026-12-22'],
    ['Dentist', 'Healthcare', null, 18500, 'once', '2026-12-29'],
    ['Garden club', 'Entertainment', null, 9500, 'annual', '2027-01-15'],
    [
      'Beacon Mobile',
      'Utilities & phones',
      'Beacon Mobile',
      9600,
      'monthly',
      '2026-12-09',
    ],
    ['Tunebox', 'Subscriptions', 'Tunebox', 1099, 'monthly', '2026-12-05'],
    ['House cleaning', 'Household', null, 14000, 'monthly', '2026-12-12'],
    ['Gym', 'Healthcare', null, 4500, 'monthly', '2026-12-27'],
    ['Water filters', 'Household', null, 7200, 'quarterly', '2027-01-10'],
    ['Life insurance', 'Insurance', null, 38400, 'annual', '2027-02-05'],
    [
      'Dry cleaning',
      'Household',
      'Blue Door Cleaners',
      3650,
      'monthly',
      '2026-12-10',
    ],
    ['Trail pass', 'Entertainment', null, 8900, 'annual', '2026-08-20'],
    // One-offs gone by: one still to settle, and two over with.
    ['Chimney sweep', 'Household', null, 15500, 'once', '2026-10-06'],
    ['Boiler service', 'Household', null, 21000, 'once', '2026-11-12', false],
    ['Tree trimming', 'Household', null, 32500, 'once', '2026-09-24', false],
  ].map(
    ([name, category, store, amount, cadence, anchor, active = true], i) => ({
      id: `pe_demo0${i}`,
      name,
      category,
      store,
      amount,
      cadence,
      anchor,
      active,
    }),
  ) as Ledger['plans'],
  kept: [],
  dismissed: [],
  baseline: null,
  setup: { skipped: [], done: [], dismissed: true },
}
const later = daysBetween(TODAY, NOW)
const then = (date: string) => addDays(date, later)
if (later) {
  for (const t of [...ledger.txns, ...moneyIn]) {
    t.date = then(t.date)
    t.month = t.date.slice(0, 7)
  }
  for (const b of ledger.balances) b.date = then(b.date)
  for (const p of [...ledger.plans, ...ledger.pay]) p.anchor = then(p.anchor)
}
const THIS = NOW.slice(0, 7)
const book = buildBook(ledger, NOW)
const out = process.argv[2]!
mkdirSync(out, { recursive: true })
const owners = ['Joint', 'Sam', 'Riley']
const save = (name: string, value: unknown) =>
  writeFileSync(join(out, name), `${JSON.stringify(value)}\n`)
save(
  'overview.json',
  monthRange(THIS, 6).map((month) => overviewView(book, { month, owners })),
)
/** Overview with one person's filter on. */
save(
  'people.json',
  ['Sam', 'Riley'].flatMap((person) =>
    monthRange(THIS, 6).map((month) =>
      overviewView(book, { month, owners, lens: { people: [person] } }),
    ),
  ),
)
save(
  'purchases.json',
  purchasesView(book, {
    lens: { from: addDays(NOW, -120), to: NOW },
    limit: 1000,
  }),
)
save('sort.json', sortView(book))
save('rules.json', rulesView(book))
save('plan.json', planView(book))
/** The Plan against one person's typical months. */
save(
  'plan-people.json',
  ['Sam', 'Riley'].map((person) => ({ person, plan: planView(book, person) })),
)
save('accounts.json', accountsView(book, moneyIn, owners))
/** What one person's Accounts, or one kind's, come to. */
const everyone = accountsView(book, moneyIn, owners)
save(
  'accounts-only.json',
  [
    ...everyone.owners.map((person) => ({ person })),
    ...everyone.groups.map((g) => ({ kind: g.title })),
  ].map((of) => {
    const { worth, baseline, time, groups, parts, closed } = accountsView(
      book,
      moneyIn,
      owners,
      of,
    )
    return {
      ...{ person: null, kind: null, ...of },
      view: { worth, baseline, time, groups, parts, closed },
    }
  }),
)
save('bank-categories.json', {
  categories: [
    ['Merchandise', 41, 12, 318240, null],
    ['Restaurants', 63, 0, 184310, 'Drinks & dining'],
    ['Travel', 6, 2, 92075, null],
  ].map(([name, purchases, unsorted, spent, means]) => ({
    name,
    purchases,
    unsorted,
    spent,
    means,
  })),
})
const months = monthRange(THIS, 6)
save('spending.json', [
  ...PERIODS.filter((p) => p !== 'month').map((period) =>
    spendingView(book, { lens: {}, period }),
  ),
  ...months.map((month) =>
    spendingView(book, { lens: {}, period: 'month', month }),
  ),
])
/** The last three months with one filter on: each Category, Account and person. */
const only: Array<Lens> = [
  ...Object.keys(T).map((c) => ({ categories: [c] })),
  ...ACCOUNTS.map((a) => ({ accounts: [a] })),
  ...['Sam', 'Riley'].map((p) => ({ people: [p] })),
]
save(
  'spending-only.json',
  only.map((lens) => ({
    lens,
    view: spendingView(book, { lens, period: '3' }),
  })),
)
save(
  'stores.json',
  planView(book).categories.map((c) => categoryView(book, c.name)),
)
