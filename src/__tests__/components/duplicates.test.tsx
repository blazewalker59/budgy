// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from 'vitest'
import { cleanup, fireEvent, screen } from '@testing-library/react'
import { ledger } from '@test/factories'
import { renderApp } from '@test/render'
import type { Txn } from '@/lib/model/types'
import { Duplicates } from '@/components/accounts/Duplicates'
import { keepDuplicatePair, mergeDuplicatePair } from '@/lib/ledger/server'

// Server functions are HTTP calls to the Worker: the only stub.
vi.mock('@/lib/ledger/server')

const base = ledger()
/** Sam's card, shown by its label chip and short name. */
const withCard = (txns: Array<Txn>) => ({
  ...base,
  accounts: [
    ...base.accounts,
    {
      name: 'Sam Apple Card',
      sourceName: 'Apple - Sam',
      owner: 'Sam',
      kind: 'credit' as const,
      institution: null,
      closed: false,
      securedBy: null,
      label: 'Sam',
      displayName: 'Apple Card',
    },
  ],
  labels: [{ name: 'Sam', color: 'teal' as const }],
  txns,
})

const txn = (over: Partial<Txn>): Txn => ({
  id: 'a',
  date: '2026-07-19',
  month: '2026-07',
  account: 'Sam Apple Card',
  description: 'TARGET',
  store: 'Target',
  sourceCategory: 'Shopping',
  amount: 856,
  category: null,
  note: null,
  ...over,
})

afterEach(() => {
  cleanup()
  vi.resetAllMocks()
})

describe('Duplicates', () => {
  it('shows nothing with no duplicates', () => {
    const { container } = renderApp(<Duplicates />, {
      ledger: withCard([txn({ id: 'only' })]),
    })
    expect(container.textContent).toBe('')
  })

  it('folds every pair into one line until opened, then one row each', async () => {
    // A starting purchase and the bank's sync of it; an upload and the
    // bank's sync of it under another name, a day earlier.
    renderApp(<Duplicates />, {
      ledger: withCard([
        txn({ id: 's1', starting: true }),
        txn({ id: 'g1', synced: true }),
        txn({ id: 's2', date: '2026-07-18', store: 'Delta', amount: 86879 }),
        txn({
          id: 'g2',
          date: '2026-07-18',
          store: 'Delta Air Lines',
          amount: 86879,
          synced: true,
        }),
      ]),
    })
    expect(screen.getByText('2 purchases may be here twice')).toBeTruthy()
    expect(screen.queryByRole('button', { name: 'Merge' })).toBeNull()

    fireEvent.click(screen.getByRole('button', { name: /2 purchases/ }))
    expect(screen.getAllByRole('button', { name: 'Merge' })).toHaveLength(2)
    // Only how the two differ: where each came from, a second name.
    const line = screen.getAllByText(/ · bank sync \+ starting$/)[0]
    // The Account by its label chip and short name, its full name spoken.
    expect(line.textContent).toMatch(
      /^SamApple CardSam Apple Card · Shopping · bank sync \+ starting$/,
    )
    expect(line.querySelector('.sr-only')?.textContent).toBe('Sam Apple Card')
    expect(screen.getByText('/ Delta Air Lines')).toBeTruthy()

    // The starting purchase goes; the bank's copy, which the next sync
    // knows, stays.
    fireEvent.click(screen.getAllByRole('button', { name: 'Merge' })[0])
    await vi.waitFor(() =>
      expect(mergeDuplicatePair).toHaveBeenCalledWith({
        data: { goes: 's1', stays: 'g1' },
      }),
    )
    fireEvent.click(screen.getAllByRole('button', { name: 'Keep both' })[1])
    await vi.waitFor(() =>
      expect(keepDuplicatePair).toHaveBeenCalledWith({
        data: { goes: 'g2', stays: 's2' },
      }),
    )
  })
})
