// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from 'vitest'
import { cleanup, screen } from '@testing-library/react'
import { ledger, txn } from '@test/factories'
import { renderApp } from '@test/render'
import { TxnList } from '@/components/shared/TxnList'

// Server functions are HTTP calls to the Worker: the only stub.
vi.mock('@/lib/ledger/server')
afterEach(cleanup)

describe('TxnList', () => {
  it('shows purchases newest first, the larger first on the same day', () => {
    renderApp(
      <TxnList
        txns={[
          txn({ date: '2026-10-01', store: 'Oldest', amount: 900 }),
          txn({ date: '2026-10-09', store: 'Smaller', amount: 100 }),
          txn({ date: '2026-10-09', store: 'Larger', amount: 500 }),
          txn({ date: '2026-10-05', store: 'Middle', amount: 300 }),
        ]}
      />,
      { ledger: ledger() },
    )
    const order = ['Larger', 'Smaller', 'Middle', 'Oldest'].map(
      (name) => screen.getAllByText(name)[0],
    )
    for (let i = 1; i < order.length; i++)
      expect(
        order[i - 1].compareDocumentPosition(order[i]) &
          Node.DOCUMENT_POSITION_FOLLOWING,
      ).toBeTruthy()
  })
})
