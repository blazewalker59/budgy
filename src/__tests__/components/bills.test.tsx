// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import {
  cleanup,
  fireEvent,
  render,
  screen,
  within,
} from '@testing-library/react'
import { ledger, plan, txn } from '../_setup/factories'
import { ORDER_KEY, UpcomingScreen } from '@/components/upcoming/UpcomingScreen'
import { BookProvider } from '@/lib/ledger/book'

const save = vi.fn()
const move = vi.fn()
vi.mock('@/lib/ledger/useLedger', () => ({
  newPlanId: () => 'pe_new',
  useSavePlan: () => ({ mutate: save }),
  useMoveTxn: () => ({ mutate: move }),
  useDeletePlan: () => ({ mutate: vi.fn() }),
}))
vi.mock('@/components/charts/lazy', () => ({
  BillsChart: ({ caption }: { caption: React.ReactNode }) => (
    <div>{caption}</div>
  ),
}))

const items = new Map<string, string>()
beforeEach(() => {
  vi.useFakeTimers({ now: new Date('2026-12-18T12:00:00Z') })
  items.clear()
  vi.stubGlobal('localStorage', {
    getItem: (k: string) => items.get(k) ?? null,
    setItem: (k: string, v: string) => void items.set(k, v),
  })
})
afterEach(() => {
  cleanup()
  vi.useRealTimers()
  vi.unstubAllGlobals()
  vi.clearAllMocks()
})

const clean = plan({
  id: 'clean',
  name: 'Dry cleaning',
  category: 'Household',
  store: null,
  amount: 3_650,
  cadence: 'monthly',
  anchor: '2026-12-10',
})
const show = () =>
  render(
    <BookProvider
      timeZone="America/New_York"
      ledger={ledger({
        plans: [
          clean,
          plan({
            id: 'rent',
            name: 'Rent',
            store: 'Landlord',
            amount: 90_000,
            cadence: 'monthly',
            anchor: '2026-12-09',
          }),
          plan({
            id: 'car',
            name: 'Car insurance',
            amount: 60_000,
            cadence: 'semiannual',
            anchor: '2027-03-03',
          }),
        ],
        txns: [
          // Bills are matched from the first purchase there is.
          txn({ date: '2026-11-20', store: 'Market', amount: 900 }),
          txn({
            id: 'maybe',
            date: '2026-12-11',
            store: 'Blue Door Cleaning',
            sourceCategory: 'Uncategorized',
            amount: 3_650,
          }),
          txn({ date: '2026-12-16', store: 'Market', amount: 900 }),
        ],
      })}
    >
      <UpcomingScreen />
    </BookProvider>,
  )

describe('Bills', () => {
  it('opens by how often, each with its totals and when', () => {
    show()
    expect(screen.getAllByRole('region').map((r) => r.ariaLabel)).toEqual([
      'Monthly',
      'Twice a year',
    ])
    expect(screen.getByRole('heading', { level: 2 }).textContent).toContain(
      '$1,037 a month · $12,438 a year',
    )
    const car = screen.getByRole('region', { name: 'Twice a year' })
    expect(car.textContent).toContain('$600 · $100 a month')
    expect(within(car).getByText('Mar 3 · Sep 3')).toBeTruthy()
    const rows = within(
      screen.getByRole('region', { name: 'Monthly' }),
    ).getAllByRole('button')
    expect(rows.map((r) => r.textContent)).toEqual([
      '9thRent overdue$900',
      '10thDry cleaning looks paid$37',
    ])
  })

  it('goes by date instead, and remembers it', () => {
    show()
    fireEvent.click(screen.getByRole('radio', { name: 'By date' }))
    expect(items.get(ORDER_KEY)).toBe('date')
    cleanup()
    show()
    expect(screen.getAllByRole('region').map((r) => r.ariaLabel)).toEqual([
      'December 2026',
      'January 2027',
      'February 2027',
    ])
    expect(screen.queryByText('Late')).toBeNull()
  })

  it('takes a purchase that looks like the payment, in one tap', () => {
    show()
    fireEvent.click(screen.getByText('Dry cleaning'))
    fireEvent.click(screen.getByRole('button', { name: 'Yes, that’s it' }))
    expect(move).toHaveBeenCalledWith({ id: 'maybe', category: 'Household' })
    expect(save).toHaveBeenCalledWith({
      ...clean,
      store: 'Blue Door Cleaning',
    })
  })
})
