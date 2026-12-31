// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from 'vitest'
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from '@testing-library/react'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import type { SessionState } from '@/lib/auth/session'
import { Onboarding } from '@/components/households/Onboarding'
import { JoinHousehold } from '@/components/households/JoinHousehold'
import { HouseholdScreen } from '@/components/households/HouseholdScreen'
import { SESSION_KEY } from '@/lib/ledger/useLedger'

const mocks = vi.hoisted(() => ({
  start: vi.fn(),
  preview: vi.fn(),
  join: vi.fn(),
  invite: vi.fn(),
  cancel: vi.fn(),
  remove: vi.fn(),
  transfer: vi.fn(),
  details: vi.fn(),
  saveSettings: vi.fn(),
  phones: vi.fn(),
  signOutPhone: vi.fn(),
  session: null as SessionState | null,
}))
// Server functions and Better Auth's client are HTTP calls: the only stubs.
vi.mock('@/lib/api/server', () => ({
  getPhones: mocks.phones,
  signOutPhone: mocks.signOutPhone,
}))
vi.mock('@/lib/households/server', () => ({
  startHousehold: mocks.start,
  getHouseholdInvite: mocks.preview,
  joinHousehold: mocks.join,
  inviteToHousehold: mocks.invite,
  cancelHouseholdInvite: mocks.cancel,
  removeHouseholdMember: mocks.remove,
  transferHouseholdOwnership: mocks.transfer,
  getHousehold: mocks.details,
  saveHouseholdSettings: mocks.saveSettings,
}))
vi.mock('@/lib/ledger/server')
vi.mock('@tanstack/react-router', () => ({
  Link: ({ children }: { children: React.ReactNode }) => (
    <a href="/">{children}</a>
  ),
}))
vi.mock('@/lib/auth/client', () => ({ signOut: vi.fn() }))

const person = {
  id: 'alice',
  name: 'Alice',
  email: 'alice@example.com',
  image: null,
  emailVerified: true,
}
const household = {
  id: 'hh_test',
  name: 'Our budget',
  role: 'owner' as const,
  timeZone: 'America/New_York',
  owners: ['Joint'],
}
const clients: Array<QueryClient> = []
function mount(component: React.ReactNode) {
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: false } },
  })
  clients.push(client)
  // The session as the server last said it, read by the real useSession.
  if (mocks.session) client.setQueryData(SESSION_KEY, mocks.session)
  return render(
    <QueryClientProvider client={client}>{component}</QueryClientProvider>,
  )
}
afterEach(() => {
  cleanup()
  for (const client of clients.splice(0)) client.clear()
  vi.resetAllMocks()
  mocks.session = null
})

describe('Household onboarding', () => {
  it('requires a name, explains privacy, and submits creation only on request', async () => {
    mocks.start.mockReturnValue(new Promise(() => {}))
    mount(<Onboarding member={person} />)
    expect(screen.getByText(/No one else can see it/)).toBeTruthy()
    expect(
      (
        screen.getByRole('button', {
          name: 'Create Household',
        }) as HTMLButtonElement
      ).disabled,
    ).toBe(true)
    fireEvent.change(screen.getByLabelText('Household name'), {
      target: { value: 'Alice and Bob' },
    })
    fireEvent.click(screen.getByRole('button', { name: 'Create Household' }))
    await waitFor(() =>
      expect(mocks.start).toHaveBeenCalledWith({
        data: {
          name: 'Alice and Bob',
          timeZone: expect.any(String),
          people: ['Alice'],
        },
      }),
    )
  })

  it('shows creation errors without losing the entered name', async () => {
    mocks.start.mockRejectedValue(
      new Error('You already belong to a Household'),
    )
    mount(<Onboarding member={person} />)
    fireEvent.change(screen.getByLabelText('Household name'), {
      target: { value: 'My budget' },
    })
    fireEvent.click(screen.getByRole('button', { name: 'Create Household' }))
    expect(await screen.findByRole('alert')).toHaveProperty(
      'textContent',
      'You already belong to a Household',
    )
    expect(
      (screen.getByLabelText('Household name') as HTMLInputElement).value,
    ).toBe('My budget')
  })
})

describe('Invitation acceptance', () => {
  it('shows the matching Household but does not automatically accept', async () => {
    mocks.session = { status: 'no-household', member: person }
    mocks.preview.mockResolvedValue({
      householdId: 'hh_other',
      name: 'Shared budget',
    })
    mocks.join.mockReturnValue(new Promise(() => {}))
    mount(<JoinHousehold token={'a'.repeat(43)} />)
    const button = await screen.findByRole('button', {
      name: 'Accept invitation',
    })
    expect(mocks.join).not.toHaveBeenCalled()
    fireEvent.click(button)
    await waitFor(() =>
      expect(mocks.join).toHaveBeenCalledWith({
        data: { token: 'a'.repeat(43) },
      }),
    )
  })

  it('does not offer acceptance when the recipient already has a Household', async () => {
    mocks.session = { status: 'member', member: person, household }
    mocks.preview.mockResolvedValue({
      householdId: 'hh_other',
      name: 'Other budget',
    })
    mount(<JoinHousehold token={'a'.repeat(43)} />)
    expect(await screen.findByRole('alert')).toHaveProperty(
      'textContent',
      expect.stringContaining('can’t join another Household'),
    )
    expect(
      screen.queryByRole('button', { name: 'Accept invitation' }),
    ).toBeNull()
  })

  it('explains a wrong-email or expired link without disclosing Household details', async () => {
    mocks.session = { status: 'no-household', member: person }
    mocks.preview.mockRejectedValue(
      new Error('This invitation is unavailable or for a different email'),
    )
    mount(<JoinHousehold token={'a'.repeat(43)} />)
    expect(await screen.findByRole('alert')).toHaveProperty(
      'textContent',
      expect.stringContaining('invited Google account'),
    )
    expect(
      screen.queryByRole('button', { name: 'Accept invitation' }),
    ).toBeNull()
    expect(mocks.join).not.toHaveBeenCalled()
  })
})

describe('Household management', () => {
  it('shows membership but hides owner actions from Members', async () => {
    mocks.session = {
      status: 'member',
      member: person,
      household: { ...household, role: 'member' },
    }
    mocks.details.mockResolvedValue({
      household: { ...household, role: 'member' },
      members: [
        { id: person.id, name: 'Alice', email: person.email, role: 'member' },
        { id: 'bob', name: 'Bob', email: 'bob@example.com', role: 'owner' },
      ],
      invites: [],
    })
    mount(<HouseholdScreen />)
    expect(await screen.findByText('Bob')).toBeTruthy()
    expect(
      screen.queryByRole('button', { name: 'Create invite link' }),
    ).toBeNull()
    expect(screen.queryByRole('button', { name: 'Remove' })).toBeNull()
  })

  it('asks for confirmation before removing a Member', async () => {
    mocks.session = { status: 'member', member: person, household }
    mocks.details.mockResolvedValue({
      household,
      members: [
        { id: person.id, name: 'Alice', email: person.email, role: 'owner' },
        { id: 'bob', name: 'Bob', email: 'bob@example.com', role: 'member' },
      ],
      invites: [],
    })
    mocks.remove.mockReturnValue(new Promise(() => {}))
    mount(<HouseholdScreen />)
    fireEvent.click(await screen.findByRole('button', { name: 'Remove' }))
    expect(mocks.remove).not.toHaveBeenCalled()
    expect(
      screen.getByText(/They lose access and their agent tokens stop working/),
    ).toBeTruthy()
    fireEvent.click(screen.getByRole('button', { name: 'Confirm' }))
    await waitFor(() =>
      expect(mocks.remove).toHaveBeenCalledWith({ data: { memberId: 'bob' } }),
    )
  })

  it('lets any Member change the name and people', async () => {
    mocks.session = {
      status: 'member',
      member: person,
      household: { ...household, role: 'member' },
    }
    mocks.details.mockResolvedValue({
      household: { ...household, role: 'member', owners: ['Joint', 'Alice'] },
      members: [
        { id: person.id, name: 'Alice', email: person.email, role: 'member' },
      ],
      invites: [],
    })
    mocks.saveSettings.mockResolvedValue({})
    mount(<HouseholdScreen />)
    const name = await screen.findByLabelText('Name')
    expect((screen.getByLabelText('Person 1') as HTMLInputElement).value).toBe(
      'Alice',
    )
    fireEvent.change(name, { target: { value: 'Our house' } })
    fireEvent.click(screen.getByRole('button', { name: 'Add a person' }))
    fireEvent.change(screen.getByLabelText('Person 2'), {
      target: { value: 'Bob' },
    })
    fireEvent.click(screen.getByRole('button', { name: 'Save' }))
    await waitFor(() =>
      expect(mocks.saveSettings).toHaveBeenCalledWith({
        data: {
          name: 'Our house',
          timeZone: 'America/New_York',
          people: ['Alice', 'Bob'],
        },
      }),
    )
    expect(await screen.findByText('Saved.')).toBeTruthy()
  })
})
