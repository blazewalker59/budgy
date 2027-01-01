import { describe, expect, it } from 'vitest'
import { ledger, plan, txn } from '@test/factories'
import type { Cadence, Plan } from '@/lib/model/types'
import { billGroups, billMonths, billWhen } from '@/lib/model/billGroups'
import { buildBook } from '@/lib/model/book'
import { dueKey, unpaidNow } from '@/lib/model/unpaid'

const TODAY = '2026-12-18'
let n = 0
const bill = (cadence: Cadence, anchor: string, over: Partial<Plan> = {}) =>
  plan({
    id: `pe_${n++}`,
    name: 'Bill',
    amount: 12_000,
    cadence,
    anchor,
    ...over,
  })

describe('billGroups', () => {
  it('groups by how often, each in the order of the month or the year', () => {
    const plans = [
      bill('annual', '2026-12-02', { id: 'dec' }),
      bill('once', '2027-01-09', { id: 'camp' }),
      bill('monthly', '2026-03-21', { id: 'late' }),
      bill('annual', '2027-02-05', { id: 'feb' }),
      bill('monthly', '2026-11-03', { id: 'early' }),
      bill('monthly', '2026-11-01', { id: 'paused', active: false }),
      bill('semiannual', '2026-08-05', { id: 'car' }),
    ]
    expect(billGroups(buildBook(ledger({ plans }), TODAY))).toEqual({
      done: [],
      monthly: 24_000 + 2000 + 2000,
      yearly: 24_000 * 12 + 24_000 + 24_000,
      groups: [
        {
          cadence: 'monthly',
          total: 24_000,
          monthly: 24_000,
          plans: ['early', 'late', 'paused'],
        },
        { cadence: 'semiannual', total: 12_000, monthly: 2000, plans: ['car'] },
        {
          cadence: 'annual',
          total: 24_000,
          monthly: 2000,
          plans: ['feb', 'dec'],
        },
        { cadence: 'once', total: 12_000, monthly: 0, plans: ['camp'] },
      ],
    })
  })
})

describe('billWhen', () => {
  it.each<[Cadence, string, string]>([
    ['monthly', '2026-12-21', '21st'],
    ['monthly', '2026-12-12', '12th'],
    ['monthly', '2026-12-03', '3rd'],
    ['monthly', '2026-01-31', 'Last day'],
    ['quarterly', '2026-11-10', 'Feb May Aug Nov, 10th'],
    ['semiannual', '2026-08-05', 'Feb 5 · Aug 5'],
    ['annual', '2026-02-05', 'Feb 5'],
    ['once', '2027-03-09', 'Mar 9'],
    ['once', '2028-03-09', 'Mar 9 ’28'],
    ['once', '2025-11-27', 'Nov 27 ’25'],
    ['once', '2026-11-27', 'Nov 27'],
  ])('%s from %s is %s', (cadence, anchor, said) => {
    expect(billWhen(bill(cadence, anchor), TODAY)).toBe(said)
  })
})

it('says a year only for a date that could be another’s', () => {
  const at = (today: string, dates: Array<string>) =>
    dates.map((d) => billWhen(bill('once', d), today))
  expect(
    at('2027-01-01', ['2026-12-30', '2026-02-01', '2026-01-31', '2025-12-30']),
  ).toEqual(['Dec 30', 'Feb 1', 'Jan 31 ’26', 'Dec 30 ’25'])
  expect(at('2027-01-31', ['2026-12-31', '2026-02-28'])).toEqual([
    'Dec 31',
    'Feb 28',
  ])
  expect(at('2028-02-29', ['2027-12-31', '2027-03-29', '2027-02-28'])).toEqual([
    'Dec 31',
    'Mar 29',
    'Feb 28 ’27',
  ])
  expect(at('2026-12-31', ['2026-01-31', '2026-01-30', '2027-01-15'])).toEqual([
    'Jan 31',
    'Jan 30 ’26',
    'Jan 15',
  ])
})

describe('a one-off gone by', () => {
  const tires = bill('once', '2026-10-27', { id: 'tires', store: 'Tread' })
  const old = txn({ date: '2026-10-01', store: 'Market', amount: 100 })
  const since = txn({ date: '2026-12-10', store: 'Market', amount: 100 })
  const paid = txn({
    date: '2026-10-28',
    store: 'Tread',
    amount: 12_000,
    sourceCategory: tires.category,
  })
  const book = (p: Plan, txns = [old, since]) =>
    buildBook(ledger({ txns, plans: [p] }), TODAY)

  it('stays, still asking, until it is paid or said to be done', () => {
    const open = book(tires)
    expect(billGroups(open).groups[0]!.plans).toEqual(['tires'])
    expect(
      unpaidNow(open).get(dueKey({ plan: tires, due: tires.anchor })),
    ).toEqual({ why: 'late' })
    expect(billMonths(open)[0]).toMatchObject({
      month: '2026-10',
      bills: [{ plan: 'tires', paid: null }],
    })
  })

  it('then is done, in no group and no total', () => {
    for (const b of [
      book(tires, [old, paid, since]),
      book({ ...tires, active: false }),
    ]) {
      expect(billGroups(b)).toEqual({
        monthly: 0,
        yearly: 0,
        groups: [],
        done: ['tires'],
      })
      expect(billMonths(b)[0]!.month).toBe('2026-12')
    }
  })
})

describe('billMonths', () => {
  it('has each due date, what was paid, and what is left from last month', () => {
    const car = bill('annual', '2026-11-30', { id: 'car', store: 'Anchor' })
    const phone = bill('monthly', '2026-06-05', {
      id: 'phone',
      store: 'Mobile',
    })
    const txns = ['2026-11-05', '2026-12-06'].map((date) =>
      txn({
        date,
        store: 'Mobile',
        amount: 12_500,
        sourceCategory: phone.category,
      }),
    )
    const book = buildBook(ledger({ txns, plans: [car, phone] }), TODAY)
    const all = billMonths(book)
    expect(all.map((m) => m.month).slice(0, 3)).toEqual([
      '2026-11',
      '2026-12',
      '2027-01',
    ])
    expect(all).toHaveLength(13)
    expect(all[0]!.bills).toEqual([
      { plan: 'car', due: '2026-11-30', amount: 12_000, paid: null },
    ])
    expect(all[1]).toEqual({
      month: '2026-12',
      monthly: 12_500,
      rest: 0,
      bills: [
        {
          plan: 'phone',
          due: '2026-12-05',
          amount: 12_500,
          paid: '2026-12-06',
        },
      ],
    })
    expect(all[12]).toMatchObject({ month: '2027-11', rest: 12_000 })
  })
})
