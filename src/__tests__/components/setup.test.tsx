// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { cleanup, fireEvent, screen, within } from '@testing-library/react'
import { MEMBER, renderApp } from '@test/render'
import { ledger, paySchedule, txn } from '@test/factories'
import type { QueryKey } from '@tanstack/react-query'
import type { Ledger } from '@/lib/model/types'
import { setSetup, setTargets } from '@/lib/ledger/server'
import { HOUSEHOLD_KEY } from '@/lib/households/useHousehold'
import { SetupChecklist } from '@/components/setup/SetupChecklist'
import { SetupScreen } from '@/components/setup/SetupScreen'

const TODAY = '2026-11-02'
const mocks = vi.hoisted(() => ({ navigate: vi.fn() }))
// Server functions are HTTP calls to the Worker: the only stubs of ours.
vi.mock('@/lib/ledger/server')
vi.mock('@/lib/households/server')
vi.mock('@/lib/updates/server')
vi.mock('@tanstack/react-router', () => ({
  Link: ({
    children,
    search,
    to,
  }: {
    children: React.ReactNode
    search?: { step?: string }
    to: string
  }) => (
    <a href={`${to}${search?.step ? `?step=${search.step}` : ''}`}>
      {children}
    </a>
  ),
  useNavigate: () => mocks.navigate,
}))
/** The Household as the server has it: one Member, no invites. */
const HOUSEHOLD: [QueryKey, unknown] = [
  [...HOUSEHOLD_KEY, 'h1', 'm1'],
  { household: MEMBER.household, members: [{ id: 'm1' }], invites: [] },
]
let current: Ledger = ledger()
function useLedger(l: Ledger) {
  current = l
}
/** The app as it renders on TODAY, with the Ledger and Household cached. */
const show = (node: React.ReactNode) =>
  renderApp(node, { ledger: current, queries: [HOUSEHOLD] })

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] })
  vi.setSystemTime(new Date(`${TODAY}T12:00:00Z`))
})
afterEach(() => {
  cleanup()
  vi.useRealTimers()
  vi.resetAllMocks()
})

describe('Finish setup on Overview', () => {
  it('shows each step done or not, as the Ledger has it', async () => {
    useLedger(ledger({ pay: [paySchedule()] }))
    show(<SetupChecklist />)
    const list = screen.getByRole('list')
    expect(within(list).getByText('Your Household').textContent).toContain(
      '(done)',
    )
    expect(within(list).getByText('Add your pay').textContent).toContain(
      '(done)',
    )
    expect(within(list).getByText('Set Targets').textContent).not.toContain(
      '(done)',
    )
    expect(screen.getByText(/3 of 9 done/)).toBeTruthy()
    expect(
      screen.getByRole('link', { name: 'Next: Invite your partner' }),
    ).toHaveProperty('href', expect.stringContaining('?step=partner'))
    fireEvent.click(screen.getByRole('button', { name: 'Put setup away' }))
    await vi.waitFor(() =>
      expect(setSetup).toHaveBeenCalledWith({ data: { dismissed: true } }),
    )
  })

  it('stays away once put away', () => {
    useLedger(ledger({ setup: { skipped: [], done: [], dismissed: true } }))
    const { container } = show(<SetupChecklist />)
    expect(container.textContent).toBe('')
  })
})

describe('Setup', () => {
  it('opens the first step not done, and skips along', async () => {
    useLedger(ledger())
    show(<SetupScreen />)
    expect(screen.getByRole('heading', { level: 2 }).textContent).toBe(
      'Invite your partner',
    )
    fireEvent.click(screen.getByRole('button', { name: 'Skip' }))
    await vi.waitFor(() =>
      expect(setSetup).toHaveBeenCalledWith({
        data: {
          step: 'partner',
          mark: 'skipped',
        },
      }),
    )
    expect(mocks.navigate).toHaveBeenCalledWith({
      search: { step: 'categories' },
    })
  })

  it('counts Categories reviewed once the Member moves on', async () => {
    useLedger(ledger())
    show(<SetupScreen step="categories" />)
    expect(screen.getByLabelText('Use Tithe')).toBeTruthy()
    fireEvent.click(screen.getByRole('button', { name: /Next/ }))
    await vi.waitFor(() =>
      expect(setSetup).toHaveBeenCalledWith({
        data: {
          step: 'categories',
          mark: 'done',
        },
      }),
    )
  })

  it('starts each Target at its typical month and saves them all', async () => {
    useLedger(
      ledger({
        txns: ['2026-08-05', '2026-09-05', '2026-10-05'].map((date) =>
          txn({ date, sourceCategory: 'Groceries', amount: 41_000 }),
        ),
      }),
    )
    show(<SetupScreen step="targets" />)
    const groceries = screen.getByLabelText(
      'Target for Groceries',
    ) as HTMLInputElement
    expect(groceries.value).toBe('410')
    fireEvent.change(groceries, { target: { value: '450' } })
    fireEvent.click(screen.getByRole('button', { name: 'Save 1 Target' }))
    await vi.waitFor(() =>
      expect(setTargets).toHaveBeenCalledWith({
        data: {
          startsMonth: '2026-11',
          targets: [{ category: 'Groceries', amount: 45_000 }],
        },
      }),
    )
  })

  it('says so when there’s no history to start Targets from', () => {
    useLedger(ledger())
    show(<SetupScreen step="targets" />)
    expect(screen.getByText(/no spending history yet/)).toBeTruthy()
    expect(
      (screen.getByLabelText('Target for Groceries') as HTMLInputElement).value,
    ).toBe('')
    expect(
      (
        screen.getByRole('button', {
          name: 'Save Targets',
        }) as HTMLButtonElement
      ).disabled,
    ).toBe(true)
  })

  it('finishes back on Overview', () => {
    useLedger(ledger())
    show(<SetupScreen step="bills" />)
    fireEvent.click(screen.getByRole('button', { name: /Finish/ }))
    expect(mocks.navigate).toHaveBeenCalledWith({ to: '/', search: {} })
  })
})
