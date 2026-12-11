/**
 * Render a component the way the app does: a real QueryClient holding the
 * session, the Ledger and any other queries the screen reads, inside the
 * real BookProvider, so its hooks (useLedger, useBook, useHousehold, …) run
 * unmocked. Only the server functions (`@/lib/…/server`), which in the
 * browser are HTTP calls to the Worker, are stubbed by the test file.
 */
import { fireEvent, render, screen, within } from '@testing-library/react'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { ledger as emptyLedger } from './factories'
import type { ReactNode } from 'react'
import type { QueryKey } from '@tanstack/react-query'
import type { SessionState } from '@/lib/auth/session'
import type { Ledger } from '@/lib/model/types'
import { BookProvider } from '@/lib/ledger/book'
import { LEDGER_KEY, SESSION_KEY } from '@/lib/ledger/useLedger'

export const MEMBER: Extract<SessionState, { status: 'member' }> = {
  status: 'member',
  member: {
    id: 'm1',
    name: 'Sam',
    email: 'sam@example.com',
    image: null,
    emailVerified: true,
  },
  household: {
    id: 'h1',
    name: 'Home',
    role: 'owner',
    timeZone: 'America/New_York',
    owners: ['Joint', 'Sam'],
  },
}

/** The Ledger's query key for a session, as useLedger builds it. */
export function ledgerKey(session: SessionState = MEMBER): QueryKey {
  return [
    ...LEDGER_KEY,
    session.status === 'member' ? session.member.id : null,
    session.status === 'member' ? session.household.id : null,
  ]
}

export interface AppOptions {
  ledger?: Ledger
  session?: SessionState
  /** More cached queries: `[key, data]`. */
  queries?: Array<[QueryKey, unknown]>
  /** Leave out the BookProvider (screens that build their own). */
  noBook?: boolean
}

export function appClient({
  ledger = emptyLedger(),
  session = MEMBER,
  queries = [],
}: AppOptions = {}) {
  const client = new QueryClient({
    defaultOptions: {
      queries: { retry: false, staleTime: Infinity },
      mutations: { retry: false },
    },
  })
  client.setQueryData(SESSION_KEY, session)
  client.setQueryData(ledgerKey(session), ledger)
  for (const [key, data] of queries) client.setQueryData(key, data)
  return client
}

export function renderApp(ui: ReactNode, options: AppOptions = {}) {
  const client = appClient(options)
  const ledger = options.ledger ?? emptyLedger()
  const tree = (node: ReactNode) => (
    <QueryClientProvider client={client}>
      {options.noBook ? (
        node
      ) : (
        <BookProvider ledger={ledger} timeZone="America/New_York">
          {node}
        </BookProvider>
      )}
    </QueryClientProvider>
  )
  const result = render(tree(ui))
  return {
    ...result,
    client,
    rerender: (node: ReactNode) => result.rerender(tree(node)),
  }
}

/**
 * A touch screen: Dropdown opens its sheet of plain option buttons, which
 * jsdom can click (Radix's pointer-driven Select it can't).
 */
export function touchScreen() {
  window.matchMedia = ((query: string) => ({
    matches: query === '(pointer: coarse)',
    media: query,
    addEventListener: () => {},
    removeEventListener: () => {},
  })) as unknown as typeof window.matchMedia
}

/** Choose `option` in the Dropdown labelled `label` (needs touchScreen()). */
export function choose(label: string, option: string | RegExp) {
  fireEvent.click(screen.getByRole('button', { name: label }))
  fireEvent.click(
    within(screen.getByRole('listbox', { name: label })).getByRole('option', {
      name: option,
    }),
  )
}
