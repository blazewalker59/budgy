import {
  HeadContent,
  Outlet,
  Scripts,
  createRootRouteWithContext,
  useRouter,
  useRouterState,
} from '@tanstack/react-router'
import appCss from '../styles.css?url'
import type { QueryClient } from '@tanstack/react-query'
import { THEME_BOOT, THEME_COLOR_BOOT, THEME_COLOR_META } from '@/lib/theme'
import { useLedgerQuery, useSession } from '@/lib/ledger/useLedger'
import { BookProvider } from '@/lib/ledger/book'
import { AppShell } from '@/components/layout/AppShell'
import { NotAllowed, SignIn } from '@/components/layout/SignIn'
import { useServiceWorker } from '@/lib/pwa'
import { Onboarding } from '@/components/households/Onboarding'
import { Mark } from '@/components/shared/Mark'
import { DemoBanner } from '@/components/demo/DemoBanner'

interface MyRouterContext {
  queryClient: QueryClient
}

export const Route = createRootRouteWithContext<MyRouterContext>()({
  head: () => ({
    meta: [
      { charSet: 'utf-8' },
      {
        name: 'viewport',
        content: 'width=device-width, initial-scale=1, viewport-fit=cover',
      },
      { title: 'Budgy' },
      { name: 'apple-mobile-web-app-capable', content: 'yes' },
      { name: 'apple-mobile-web-app-status-bar-style', content: 'default' },
      { name: 'apple-mobile-web-app-title', content: 'Budgy' },
      { name: 'mobile-web-app-capable', content: 'yes' },
      { name: 'robots', content: 'noindex' },
      {
        name: 'description',
        content:
          'A shared household budget. See your spending, plan for bills and track balances together.',
      },
    ],
    links: [
      { rel: 'stylesheet', href: appCss },
      { rel: 'manifest', href: '/manifest.json' },
      { rel: 'icon', type: 'image/svg+xml', href: '/favicon.svg' },
      { rel: 'apple-touch-icon', href: '/apple-touch-icon.png' },
    ],
  }),
  shellComponent: RootDocument,
  component: Gate,
  errorComponent: Crashed,
  notFoundComponent: NotFound,
})

function NotFound() {
  return <p className="p-8 text-center text-muted">Page not found.</p>
}

/**
 * Budgy is for the Household's Members only (docs/adr/0001): a visitor
 * sees sign-in, a stranger who signed in is told so, a Member gets the app.
 */
function Gate() {
  useServiceWorker()
  const session = useSession()
  const state = session.data
  const pathname = useRouterState({ select: (s) => s.location.pathname })
  const invitation = /^\/join\/[^/]+$/.test(pathname)
  // The demo sandbox stands apart from the Ledger (docs/adr/0015).
  const sandbox = pathname === '/admin'
  const ledger = useLedgerQuery(
    state?.status === 'member' && !invitation && !sandbox,
  )
  if (session.isPending) return <Splash />
  if (session.isError) return <Crashed error={session.error} />
  if (state?.status === 'not-allowed') return <NotAllowed email={state.email} />
  if (state?.status !== 'member' && state?.status !== 'no-household')
    return <SignIn callbackURL={invitation ? pathname : '/'} />
  // While an admin acts as a Demo persona, every screen says so.
  const demo = (page: React.ReactNode) =>
    state.demo ? (
      <div style={{ '--demo-banner': '2.5rem' } as React.CSSProperties}>
        <DemoBanner demo={state.demo} />
        {page}
      </div>
    ) : (
      page
    )
  if (sandbox) return demo(state.admin ? <Outlet /> : <NotFound />)
  if (invitation) return demo(<Outlet />)
  if (state.status === 'no-household')
    return demo(<Onboarding member={state.member} />)
  if (ledger.isError) return <Crashed error={ledger.error} />
  if (!ledger.data) return <Splash />
  return demo(
    <BookProvider ledger={ledger.data} timeZone={state.household.timeZone}>
      <AppShell member={state.member} admin={state.admin === true}>
        <Outlet />
      </AppShell>
    </BookProvider>,
  )
}

function Crashed({ error }: { error: unknown }) {
  return (
    <div className="flex min-h-dvh flex-col items-center justify-center gap-3 bg-background px-6 text-center">
      <p className="text-lg font-bold">Something went wrong</p>
      <p className="max-w-sm text-sm text-muted">
        {error instanceof Error ? error.message : 'Try reloading the page.'}
      </p>
      <button
        type="button"
        onClick={() => window.location.reload()}
        className="btn-main min-h-11 px-5 text-sm"
      >
        Reload
      </button>
    </div>
  )
}

function Splash() {
  return (
    <div className="flex min-h-dvh items-center justify-center bg-background">
      <span role="img" aria-label="Budgy" className="animate-pulse">
        <Mark size={48} />
      </span>
    </div>
  )
}

function RootDocument({ children }: { children: React.ReactNode }) {
  // The Content-Security-Policy nonce (src/lib/securityHeaders.ts). Only the
  // server has it; browsers hide it from the DOM, so it never matches.
  const nonce = useRouter().options.ssr?.nonce
  return (
    // The boot script sets the theme class before hydration, so the
    // server-rendered class differs by design.
    <html lang="en" suppressHydrationWarning>
      <head>
        <script
          nonce={nonce}
          suppressHydrationWarning
          dangerouslySetInnerHTML={{ __html: THEME_BOOT }}
        />
        <HeadContent />
        {THEME_COLOR_META.map((m) => (
          <meta key={m.media} {...m} />
        ))}
        <script
          nonce={nonce}
          suppressHydrationWarning
          dangerouslySetInnerHTML={{ __html: THEME_COLOR_BOOT }}
        />
      </head>
      <body>
        {children}
        <Scripts />
      </body>
    </html>
  )
}
