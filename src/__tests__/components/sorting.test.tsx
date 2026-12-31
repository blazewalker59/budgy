// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from 'vitest'
import { cleanup, screen } from '@testing-library/react'
import { ledger, txn } from '@test/factories'
import { choose, renderApp, touchScreen } from '@test/render'
import {
  getBankCategories,
  setBankCategory,
  setStoreRule,
} from '@/lib/ledger/server'
import { UnsortedStores } from '@/components/setup/UnsortedStores'
import { BankCategories } from '@/components/accounts/BankCategories'

// Server functions are HTTP calls to the Worker: the only stub.
vi.mock('@/lib/ledger/server')
touchScreen()
afterEach(() => {
  cleanup()
  vi.resetAllMocks()
})

describe('UnsortedStores', () => {
  it('files a Store for good with a store-wide rule', async () => {
    renderApp(<UnsortedStores />, {
      ledger: ledger({
        txns: [txn({ store: 'Gym', sourceCategory: 'Uncategorized' })],
      }),
    })
    choose('Category for Gym', 'Big Purchases')
    await vi.waitFor(() =>
      expect(setStoreRule).toHaveBeenCalledWith({
        data: { sourceCategory: '*', store: 'Gym', category: 'Big Purchases' },
      }),
    )
  })

  it('says when nothing is left', () => {
    renderApp(<UnsortedStores />, { ledger: ledger({ txns: [txn()] }) })
    expect(screen.getByRole('status').textContent).toBe(
      'Nothing left to categorize.',
    )
  })
})

describe('BankCategories', () => {
  it('lists the bank’s categories and files one', async () => {
    const bank = [
      { name: 'Medical', purchases: 3, unsorted: 2, spent: 9000, means: null },
    ]
    vi.mocked(getBankCategories).mockResolvedValue(bank as never)
    renderApp(<BankCategories />)
    expect(await screen.findByText(/2 to categorize/)).toBeTruthy()
    choose('Category for Medical', 'Big Purchases')
    await vi.waitFor(() =>
      expect(setBankCategory).toHaveBeenCalledWith({
        data: { name: 'Medical', category: 'Big Purchases' },
      }),
    )
  })
})
