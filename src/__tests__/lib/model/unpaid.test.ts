import { describe, expect, it } from 'vitest'
import { ledger, plan, txn } from '@test/factories'
import type { Plan, Txn } from '@/lib/model/types'
import { planView } from '@/lib/api/planView'
import { buildBook } from '@/lib/model/book'

const TODAY = '2026-12-18'
const bill = (over: Partial<Plan> = {}) =>
  plan({
    name: 'Streamly Premium',
    category: 'Subscriptions',
    store: 'Streamly',
    amount: 1799,
    cadence: 'monthly',
    anchor: '2026-06-12',
    ...over,
  })
const paid = (date: string, over: Partial<Txn> = {}) =>
  txn({
    date,
    store: 'Streamly',
    sourceCategory: 'Subscriptions',
    amount: 1799,
    account: 'Card',
    ...over,
  })
const before = ['2026-10-12', '2026-11-12'].map((d) => paid(d))
/** The card has been used since, so a missing charge is really missing. */
const since = paid('2026-12-16', { store: 'Market', sourceCategory: 'Food' })
const why = (txns: Array<Txn>, p = bill()) =>
  planView(buildBook(ledger({ txns, plans: [p] }), TODAY)).bills[0]!.unpaid

describe('unpaid', () => {
  it('is late only when nothing explains it', () => {
    expect(why([...before, since])).toEqual({ why: 'late' })
  })

  it('is nothing once paid, or before it is due', () => {
    expect(why([...before, since, paid('2026-12-13')])).toBeNull()
    expect(why([], bill({ cadence: 'once', anchor: TODAY }))).toBeNull()
  })

  it('still says why about a one-off long gone', () => {
    const p = bill({ cadence: 'once', anchor: '2026-11-02' })
    const old = paid('2026-09-01')
    const like = paid('2026-11-04', { sourceCategory: 'Entertainment' })
    expect(why([old, since], p)).toEqual({ why: 'late' })
    expect(why([old, since, like], p)).toMatchObject({ why: 'maybe' })
    expect(why([old, since, paid('2026-11-04')], p)).toBeNull()
  })

  it('waits for a charge to post', () => {
    const p = bill({ anchor: '2026-06-15' })
    expect(why([...before, since], p)).toEqual({ why: 'posting' })
  })

  it('says when the Account that pays it is behind', () => {
    const other = { ...since, id: 'other', account: 'Another card' }
    expect(why([...before, other])).toEqual({
      why: 'behind',
      account: 'Card',
      last: '2026-11-12',
    })
  })

  it('finds the charge under another Category, name or case', () => {
    for (const over of [
      { sourceCategory: 'Entertainment' },
      { store: 'STREAMLY' },
      { store: 'Google', description: 'GOOGLE *STREAMLY', amount: 1899 },
      { store: 'Google', description: 'GOOGLE' },
    ])
      expect(why([...before, since, paid('2026-12-14', over)])).toMatchObject({
        why: 'maybe',
        charge: { date: '2026-12-14' },
      })
  })

  it('takes no purchase that is only a little like it', () => {
    for (const over of [
      { store: 'Google', description: 'GOOGLE', amount: 2400 },
      { store: 'Premium Parking', amount: 1799, sourceCategory: 'Food' },
      { date: '2026-11-25', sourceCategory: 'Food' },
    ])
      expect(why([...before, since, paid('2026-12-14', over)])).toEqual({
        why: 'late',
      })
  })

  it('leaves a purchase that paid another bill to that one', () => {
    const other = bill({ id: 'pe_other', name: 'Tunebox', store: 'Tunebox' })
    const txns = [...before, since, paid('2026-12-13', { store: 'Tunebox' })]
    const book = buildBook(ledger({ txns, plans: [bill(), other] }), TODAY)
    const its = planView(book).bills.find((b) => b.plan.store === 'Streamly')!
    expect(its.unpaid).toEqual({ why: 'late' })
  })
})
