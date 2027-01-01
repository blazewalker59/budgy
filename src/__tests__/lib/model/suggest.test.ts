import { describe, expect, it } from 'vitest'
import { ledger, txn } from '@test/factories'
import { indexLedger } from '@/lib/model/ledger'
import { suggester } from '@/lib/model/suggest'

const TODAY = '2026-09-30'
const best = (
  txns: Parameters<typeof ledger>[0],
  store: string,
  amount = 2000,
) => suggester(indexLedger(ledger(txns)), TODAY)({ store, amount })

describe('Where a purchase likely goes', () => {
  it("puts where Members Moved the Store's others first", () => {
    const order = best(
      {
        txns: [
          txn({ store: 'Corner Shop', category: 'Household' }),
          ...Array.from({ length: 20 }, () =>
            txn({ store: 'Kroger', sourceCategory: 'Groceries' }),
          ),
        ],
      },
      'CORNER SHOP',
    )
    expect(order[0]).toBe('Household')
  })

  it('goes by a word shared with another Store before by habit', () => {
    const order = best(
      {
        txns: [
          txn({ store: 'Elm Hardware', sourceCategory: 'Household' }),
          ...Array.from({ length: 20 }, () =>
            txn({ store: 'Kroger', sourceCategory: 'Groceries' }),
          ),
        ],
      },
      'Brightside Hardware',
    )
    expect(order.slice(0, 2)).toEqual(['Household', 'Groceries'])
  })

  it('offers every Category once, and never Uncategorized', () => {
    const order = best(
      { txns: [txn({ store: 'Gym', sourceCategory: 'Uncategorized' })] },
      'Gym',
    )
    expect(new Set(order).size).toBe(order.length)
    expect(order).not.toContain('Uncategorized')
    expect(order.length).toBeGreaterThan(0)
  })
})
