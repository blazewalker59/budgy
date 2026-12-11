// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from 'vitest'
import {
  cleanup,
  fireEvent,
  screen,
  waitFor,
  within,
} from '@testing-library/react'
import { renderApp } from '@test/render'
import { ledger } from '../_setup/factories'
import type { Account, Ledger } from '@/lib/model/types'
import {
  addLabel,
  changeLabel,
  labelManyAccounts,
  removeLabel,
  saveAccount,
} from '@/lib/ledger/server'
import { AccountsScreen } from '@/components/accounts/AccountsScreen'
import { AccountSheet } from '@/components/accounts/AccountSheet'

// Server functions are HTTP calls to the Worker: the only stubs of ours.
vi.mock('@/lib/ledger/server')
vi.mock('@/lib/households/server')
vi.mock('@/lib/updates/server')
vi.mock('@/lib/moneyIn/server')
vi.mock('@tanstack/react-router', () => ({
  useNavigate: () => vi.fn(),
  useRouterState: ({
    select,
  }: {
    select: (s: { location: { pathname: string; search: object } }) => unknown
  }) => select({ location: { pathname: '/accounts', search: {} } }),
  Link: ({ children }: { children: React.ReactNode }) => <a>{children}</a>,
}))
const acct = (name: string, over: Partial<Account> = {}): Account => ({
  name,
  sourceName: name,
  owner: 'Joint',
  kind: 'education',
  institution: null,
  closed: false,
  securedBy: null,
  label: null,
  displayName: null,
  ...over,
})

function book(over: Partial<Ledger> = {}) {
  return ledger({
    accounts: [
      acct('Addie 529', { label: 'Addie', displayName: '529' }),
      acct('Addie Trump Account'),
      acct('Addie’s Savings', { kind: 'savings' }),
      acct('Asher 529'),
    ],
    labels: [
      { name: 'Addie', color: 'pink' },
      { name: 'Asher', color: 'blue' },
    ],
    ...over,
  })
}

const mount = (node: React.ReactNode, l: Ledger = book()) =>
  renderApp(node, { ledger: l })

/** What the sheet last sent to save an Account. */
const lastSaved = () =>
  (
    vi.mocked(saveAccount).mock.calls.at(-1)?.[0] as unknown as {
      data: Account
    }
  ).data

afterEach(() => {
  cleanup()
  vi.resetAllMocks()
})

describe('Accounts list', () => {
  it('names a labelled Account by its chip and short name, its full name spoken', () => {
    mount(<AccountsScreen lens={{}} tab="accounts" />)
    const row = screen.getByRole('button', { name: /^Addie 529/ })
    const chip = within(row).getByText('Addie')
    expect(chip.className).toContain('bg-[var(--label-bg)]')
    expect(chip.getAttribute('style')).toContain('--label-bg: #fce7f3')
    expect(within(row).getByText('529')).toBeTruthy()
    expect(row.querySelector('[title="Addie 529"]')).toBeTruthy()
    // Without a label or Shown as, just the name.
    const plain = screen.getByRole('button', { name: /^Asher 529/ })
    expect(plain.querySelector('.sr-only')).toBeNull()
  })
})

describe('Account sheet', () => {
  it('heads a labelled Account with its chip, short name and full name', () => {
    mount(<AccountSheet name="Addie 529" onClose={() => {}} />)
    const dialog = screen.getByRole('dialog', { name: 'Addie 529' })
    const header = dialog.querySelector('.text-base.font-bold')!
    expect(header.textContent).toBe('Addie529Addie 529Addie 529')
    expect(
      within(dialog).getByRole('button', { name: 'Label: Addie' }),
    ).toBeTruthy()
    expect(
      (within(dialog).getByLabelText('Shown as') as HTMLInputElement).value,
    ).toBe('529')
  })

  it('suggests Shown as from a chosen label, and offers it to the others', async () => {
    mount(<AccountSheet name="Addie Trump Account" onClose={() => {}} />)
    fireEvent.click(screen.getByRole('button', { name: 'Label: none' }))
    fireEvent.click(screen.getByRole('radio', { name: 'Addie' }))
    await waitFor(() =>
      expect(saveAccount).toHaveBeenCalledWith({
        data: expect.objectContaining({
          name: 'Addie Trump Account',
          label: 'Addie',
          displayName: 'Trump Account',
          isNew: false,
        }),
      }),
    )
    expect((screen.getByLabelText('Shown as') as HTMLInputElement).value).toBe(
      'Trump Account',
    )
    fireEvent.click(
      screen.getByRole('button', {
        name: 'Also label 1 other account starting with Addie',
      }),
    )
    await waitFor(() =>
      expect(labelManyAccounts).toHaveBeenCalledWith({
        data: {
          label: 'Addie',
          accounts: [{ name: 'Addie’s Savings', displayName: 'Savings' }],
        },
      }),
    )
  })

  it('makes a new label with a colour, then gives it to the Account', async () => {
    mount(<AccountSheet name="Asher 529" onClose={() => {}} />, {
      ...book(),
      labels: [{ name: 'Addie', color: 'pink' }],
    })
    fireEvent.click(screen.getByRole('button', { name: 'Label: none' }))
    fireEvent.change(screen.getByLabelText('New label'), {
      target: { value: 'Asher' },
    })
    fireEvent.click(screen.getByRole('radio', { name: 'Violet' }))
    fireEvent.click(screen.getByRole('button', { name: 'Add' }))
    await waitFor(() =>
      expect(addLabel).toHaveBeenCalledWith({
        data: { name: 'Asher', color: 'violet' },
      }),
    )
    await waitFor(() =>
      expect(saveAccount).toHaveBeenCalledWith({
        data: expect.objectContaining({ label: 'Asher', displayName: '529' }),
      }),
    )
  })

  it('won’t make a label whose name is taken in any case', () => {
    mount(<AccountSheet name="Asher 529" onClose={() => {}} />)
    fireEvent.click(screen.getByRole('button', { name: 'Label: none' }))
    fireEvent.change(screen.getByLabelText('New label'), {
      target: { value: 'asher' },
    })
    expect(
      screen.getByText('There’s already a label called asher.'),
    ).toBeTruthy()
    expect(
      (screen.getByRole('button', { name: 'Add' }) as HTMLButtonElement)
        .disabled,
    ).toBe(true)
  })

  it('renames, recolours and deletes labels, saying how many Accounts use one', async () => {
    mount(<AccountSheet name="Asher 529" onClose={() => {}} />)
    fireEvent.click(screen.getByRole('button', { name: 'Label: none' }))
    fireEvent.click(screen.getByRole('button', { name: 'Manage labels' }))
    const rename = screen.getByLabelText('Rename Addie')
    fireEvent.change(rename, { target: { value: 'Adelaide' } })
    fireEvent.blur(rename)
    await waitFor(() =>
      expect(changeLabel).toHaveBeenCalledWith({
        data: { from: 'Addie', name: 'Adelaide', color: 'pink' },
      }),
    )
    fireEvent.click(
      screen.getByRole('button', { name: 'Asher’s colour: Blue' }),
    )
    fireEvent.click(screen.getByRole('radio', { name: 'Green' }))
    await waitFor(() =>
      expect(changeLabel).toHaveBeenCalledWith({
        data: { from: 'Asher', name: 'Asher', color: 'green' },
      }),
    )
    fireEvent.click(screen.getByRole('button', { name: 'Delete Addie' }))
    const ask = screen.getByRole('alertdialog', {
      name: 'Delete the label Addie?',
    })
    expect(ask.textContent).toContain('1 account uses it (Addie 529)')
    fireEvent.click(within(ask).getByRole('button', { name: 'Delete' }))
    await waitFor(() =>
      expect(removeLabel).toHaveBeenCalledWith({ data: { name: 'Addie' } }),
    )
  })

  it('clears the label, keeping Shown as', async () => {
    mount(<AccountSheet name="Addie 529" onClose={() => {}} />)
    fireEvent.click(screen.getByRole('button', { name: 'Label: Addie' }))
    fireEvent.click(screen.getByRole('radio', { name: 'None' }))
    await waitFor(() => expect(saveAccount).toHaveBeenCalled())
    const saved = lastSaved()
    expect(saved.label).toBeNull()
    expect(saved).not.toHaveProperty('displayName')
  })

  it('leaves the label alone when other details change', async () => {
    mount(<AccountSheet name="Addie 529" onClose={() => {}} />)
    const institution = screen.getByLabelText('Institution')
    fireEvent.change(institution, { target: { value: 'Path2College' } })
    fireEvent.blur(institution)
    await waitFor(() => expect(saveAccount).toHaveBeenCalled())
    const saved = lastSaved()
    expect(saved.institution).toBe('Path2College')
    expect(saved).not.toHaveProperty('label')
    expect(saved).not.toHaveProperty('displayName')
  })
})
