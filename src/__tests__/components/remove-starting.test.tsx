// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from 'vitest'
import { cleanup, fireEvent, screen } from '@testing-library/react'
import { renderApp } from '@test/render'
import { RemoveStarting } from '@/components/accounts/RemoveStarting'
import { removeStartingPurchases } from '@/lib/ledger/server'

// Server functions are HTTP calls to the Worker: the only stub.
vi.mock('@/lib/ledger/server')
afterEach(() => {
  cleanup()
  vi.resetAllMocks()
})

describe('RemoveStarting', () => {
  it('asks before removing, and Cancel backs out', () => {
    renderApp(<RemoveStarting count={2326} />)
    fireEvent.click(screen.getByRole('button', { name: 'Remove all 2,326' }))
    expect(screen.getByRole('alertdialog').textContent).toContain(
      'Remove 2,326 starting purchases?',
    )
    expect(removeStartingPurchases).not.toHaveBeenCalled()
    fireEvent.click(screen.getByRole('button', { name: 'Cancel' }))
    expect(screen.queryByRole('alertdialog')).toBeNull()
    expect(removeStartingPurchases).not.toHaveBeenCalled()
  })

  it('removes every Account’s, or one Account’s, once confirmed', async () => {
    renderApp(<RemoveStarting count={30} />)
    fireEvent.click(screen.getByRole('button', { name: 'Remove all 30' }))
    fireEvent.click(screen.getByRole('button', { name: 'Remove' }))
    await vi.waitFor(() =>
      expect(removeStartingPurchases).toHaveBeenCalledWith({ data: {} }),
    )
    cleanup()
    renderApp(<RemoveStarting account="Card" count={1} />)
    fireEvent.click(
      screen.getByRole('button', { name: 'Remove 1 starting purchase' }),
    )
    expect(screen.getByRole('alertdialog').textContent).toContain('from Card?')
    fireEvent.click(screen.getByRole('button', { name: 'Remove' }))
    await vi.waitFor(() =>
      expect(removeStartingPurchases).toHaveBeenLastCalledWith({
        data: { account: 'Card' },
      }),
    )
  })
})
