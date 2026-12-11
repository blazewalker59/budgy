// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from 'vitest'
import { cleanup, fireEvent, screen } from '@testing-library/react'
import { ledger, txn } from '@test/factories'
import { renderApp } from '@test/render'
import { CategoryControls } from '@/components/budget/CategoryControls'
import {
  removeCategory,
  renameCategoryEverywhere,
  setCategoryHidden,
} from '@/lib/ledger/server'

// Server functions are HTTP calls to the Worker: the only stub.
vi.mock('@/lib/ledger/server')
afterEach(() => {
  cleanup()
  vi.resetAllMocks()
})

describe('CategoryControls', () => {
  it('renames a Category, refusing a name already taken', async () => {
    const onRenamed = vi.fn()
    renderApp(<CategoryControls name="Pets" onRenamed={onRenamed} />, {
      ledger: ledger({ txns: [txn({ sourceCategory: 'Pets' })] }),
    })
    fireEvent.click(screen.getByRole('button', { name: 'Rename Pets' }))
    const input = screen.getByLabelText('New name for Pets')
    fireEvent.change(input, { target: { value: 'groceries' } })
    fireEvent.click(screen.getByRole('button', { name: 'Rename' }))
    expect(renameCategoryEverywhere).not.toHaveBeenCalled()
    fireEvent.change(input, { target: { value: 'Dog' } })
    fireEvent.click(screen.getByRole('button', { name: 'Rename' }))
    await vi.waitFor(() =>
      expect(renameCategoryEverywhere).toHaveBeenCalledWith({
        data: { from: 'Pets', to: 'Dog' },
      }),
    )
    expect(onRenamed).toHaveBeenCalledWith('Dog')
  })

  it('only hides a Category in use, but deletes an unused one after asking', async () => {
    const { unmount } = renderApp(<CategoryControls name="Pets" />, {
      ledger: ledger({ txns: [txn({ sourceCategory: 'Pets' })] }),
    })
    expect(screen.queryByRole('button', { name: 'Delete Pets' })).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: 'Hide Pets' }))
    await vi.waitFor(() =>
      expect(setCategoryHidden).toHaveBeenCalledWith({
        data: { name: 'Pets', hidden: true },
      }),
    )
    unmount()

    renderApp(<CategoryControls name="Tithe" />, {
      ledger: ledger({ txns: [] }),
    })
    fireEvent.click(screen.getByRole('button', { name: 'Delete Tithe' }))
    expect(removeCategory).not.toHaveBeenCalled()
    fireEvent.click(screen.getByRole('button', { name: 'Delete' }))
    await vi.waitFor(() =>
      expect(removeCategory).toHaveBeenCalledWith({ data: { name: 'Tithe' } }),
    )
  })

  it('shows a hidden Category can come back', async () => {
    const l = ledger({ txns: [] })
    renderApp(<CategoryControls name="Kids" />, {
      ledger: {
        ...l,
        categories: l.categories.map((c) =>
          c.name === 'Kids' ? { ...c, hidden: true } : c,
        ),
      },
    })
    expect(screen.getByText(/Its purchases still count/)).toBeTruthy()
    fireEvent.click(screen.getByRole('button', { name: 'Show Kids' }))
    await vi.waitFor(() =>
      expect(setCategoryHidden).toHaveBeenCalledWith({
        data: { name: 'Kids', hidden: false },
      }),
    )
  })
})
