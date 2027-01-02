/** Public-facing introduction. The preview is fictional and never reads a Ledger. */
import { ArrowRight, CalendarDays, PieChart, Users, Wallet } from 'lucide-react'
import { useState } from 'react'
import { Mark } from '@/components/shared/Mark'
import { signIn } from '@/lib/auth/client'

export function GoogleSignInButton({
  callbackURL = '/',
  compact = false,
}: {
  callbackURL?: string
  compact?: boolean
}) {
  const [pending, setPending] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const start = async () => {
    setPending(true)
    setError(null)
    try {
      const result = await signIn.social({ provider: 'google', callbackURL })
      if (result.error) {
        setError(result.error.message ?? 'Couldn’t start sign-in. Try again.')
        setPending(false)
      }
    } catch {
      setError('Couldn’t start sign-in. Try again.')
      setPending(false)
    }
  }
  return (
    <div>
      <button
        type="button"
        disabled={pending}
        onClick={() => void start()}
        className={`btn-main min-h-11 gap-2 ${compact ? 'px-4 text-xs sm:text-sm' : 'w-full px-6 py-3 text-sm sm:w-auto'}`}
      >
        {pending ? 'Opening Google…' : 'Sign in with Google'}
        {!compact && <ArrowRight size={16} aria-hidden />}
      </button>
      {error && (
        <p role="alert" className="mt-2 max-w-sm text-sm text-over">
          {error}
        </p>
      )}
    </div>
  )
}

const FEATURES = [
  {
    icon: PieChart,
    title: 'Know where the money went',
  },
  {
    icon: CalendarDays,
    title: 'Plan for what’s coming',
  },
  {
    icon: Wallet,
    title: 'Track balances',
  },
  {
    icon: Users,
    title: 'Share it',
  },
] as const

export function SignedOutHome() {
  return (
    <div className="min-h-dvh bg-background">
      <header className="mx-auto flex max-w-6xl items-center justify-between gap-4 px-5 py-5 sm:px-8">
        <a
          href="/"
          aria-label="Budgy home"
          className="flex items-center gap-2 text-xl font-extrabold tracking-tight"
        >
          <Mark size={28} /> budgy
        </a>
        <GoogleSignInButton compact />
      </header>

      <main>
        <section
          aria-labelledby="welcome-heading"
          className="mx-auto grid max-w-6xl items-center gap-10 px-5 pb-14 pt-8 sm:px-8 sm:pb-20 sm:pt-16 lg:grid-cols-[1.05fr_1fr] lg:gap-16"
        >
          <div>
            <p className="mb-5 text-sm font-semibold text-muted">
              A budget for two
            </p>
            <h1
              id="welcome-heading"
              className="max-w-xl text-4xl leading-[1.08] font-extrabold tracking-tight sm:text-5xl lg:text-6xl"
            >
              Know your spending.
              <br />
              Plan life together.
            </h1>
            <div className="mt-8 space-y-3">
              <GoogleSignInButton />
              <p className="max-w-sm text-xs leading-relaxed text-muted">
                Invite-only. Open your invitation’s link to join.
              </p>
            </div>
          </div>
          <BudgetPreview />
        </section>

        <section
          aria-labelledby="features-heading"
          className="border-y border-border"
        >
          <div className="mx-auto max-w-6xl px-5 py-12 sm:px-8 sm:py-16">
            <h2
              id="features-heading"
              className="text-2xl font-extrabold tracking-tight sm:text-3xl"
            >
              What you get
            </h2>
            <div className="mt-9 grid gap-8 sm:grid-cols-2 lg:grid-cols-4">
              {FEATURES.map(({ icon: Icon, title }) => (
                <article key={title}>
                  <Icon size={22} className="mb-3 text-muted" aria-hidden />
                  <h3 className="text-base font-bold">{title}</h3>
                </article>
              ))}
            </div>
          </div>
        </section>

        <section
          aria-labelledby="start-heading"
          className="mx-auto grid max-w-6xl gap-8 px-5 py-12 sm:px-8 sm:py-16 lg:grid-cols-[1fr_1.2fr] lg:gap-16"
        >
          <div>
            <h2
              id="start-heading"
              className="text-2xl font-extrabold tracking-tight sm:text-3xl"
            >
              Getting started
            </h2>
          </div>
          <ol className="space-y-5">
            {[
              'Set up your Household',
              'Add your accounts',
              'Set your budget',
            ].map((title, index) => (
              <li key={title} className="flex items-center gap-4">
                <span className="flex size-8 shrink-0 items-center justify-center rounded-full border border-rim text-xs font-bold">
                  {index + 1}
                </span>
                <h3 className="text-base font-bold">{title}</h3>
              </li>
            ))}
          </ol>
        </section>
      </main>

      <footer className="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-3 border-t border-border px-5 py-6 text-xs text-muted sm:px-8">
        <p className="font-semibold">budgy · A household budget for two</p>
      </footer>
    </div>
  )
}

function BudgetPreview() {
  return (
    <section
      aria-label="Illustrative budget preview"
      className="relative rounded-3xl border border-border bg-surface p-5 sm:p-7"
    >
      <div className="flex items-center justify-between gap-3">
        <span className="text-sm font-extrabold">Your month, at a glance</span>
        <span className="rounded-full bg-accent-soft px-2.5 py-1 text-[10px] font-semibold text-muted">
          Example data
        </span>
      </div>
      <div className="mt-6">
        <p className="text-xs font-semibold text-muted">Everyday spending</p>
        <p className="mt-2 text-3xl font-extrabold tracking-tight sm:text-4xl">
          $1,685{' '}
          <span className="text-sm font-medium tracking-normal text-muted">
            of $2,400
          </span>
        </p>
        <div
          className="mt-4 h-2 overflow-hidden rounded-full bg-border"
          aria-hidden
        >
          <div className="h-full w-[70.2%] rounded-full bg-accent" />
        </div>
        <p className="mt-3 flex items-center text-xs font-semibold text-good">
          $715 left
        </p>
      </div>
      <div className="mt-6 space-y-4">
        <p className="head">Categories</p>
        {[
          {
            name: 'Groceries',
            spent: '$425',
            target: '$650',
            width: '65.4%',
            color: 'bg-bar',
          },
          {
            name: 'Drinks & dining',
            spent: '$230',
            target: '$250',
            width: '92%',
            color: 'bg-bar',
          },
          {
            name: 'Shopping',
            spent: '$110',
            target: '$200',
            width: '55%',
            color: 'bg-bar',
          },
        ].map((category) => (
          <div key={category.name}>
            <div className="mb-1.5 flex justify-between gap-2 text-xs">
              <span className="font-semibold">{category.name}</span>
              <span>
                {category.spent}{' '}
                <span className="text-muted">/ {category.target}</span>
              </span>
            </div>
            <div
              className="h-1.5 overflow-hidden rounded-full bg-border"
              aria-hidden
            >
              <div
                className={`h-full rounded-full ${category.color}`}
                style={{ width: category.width }}
              />
            </div>
          </div>
        ))}
      </div>
      <div className="mt-6 flex items-center gap-3 border-t border-border pt-4">
        <div className="flex size-9 shrink-0 items-center justify-center rounded-full border border-border text-muted">
          <CalendarDays size={18} aria-hidden />
        </div>
        <div className="min-w-0 flex-1">
          <p className="text-xs font-bold">Car insurance</p>
          <p className="mt-0.5 text-[11px] text-muted">Due next month</p>
        </div>
        <span className="text-sm font-bold">$320</span>
      </div>
    </section>
  )
}
