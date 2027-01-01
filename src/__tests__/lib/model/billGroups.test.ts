import { describe, expect, it } from 'vitest'
import { ledger, plan, txn } from '@test/factories'
import type { Cadence, Plan } from '@/lib/model/types'
import { billGroups, billMonths, billWhen } from '@/lib/model/billGroups'
import { buildBook } from '@/lib/model/book'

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
    expect(billGroups(plans)).toEqual({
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
    ['once', '2028-03-09', 'Mar 9, 2028'],
  ])('%s from %s is %s', (cadence, anchor, said) => {
    expect(billWhen(bill(cadence, anchor), TODAY)).toBe(said)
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
