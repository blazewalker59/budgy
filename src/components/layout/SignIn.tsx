import { GoogleSignInButton, SignedOutHome } from './SignedOutHome'
import { Mark } from '@/components/shared/Mark'
import { signOut } from '@/lib/auth/client'

function Frame({ children }: { children: React.ReactNode }) {
  return (
    <main className="flex min-h-dvh items-center justify-center bg-background px-4">
      <div className="w-full max-w-sm p-8 text-center">
        <Mark size={56} className="mx-auto mb-5" />
        {children}
      </div>
    </main>
  )
}

export function SignIn({ callbackURL = '/' }: { callbackURL?: string }) {
  if (callbackURL === '/') return <SignedOutHome />
  return (
    <Frame>
      <h1 className="text-2xl font-extrabold tracking-tight">
        Join your Household
      </h1>
      <p className="mt-2 text-sm text-muted">
        Use the Google account your invitation was sent to.
      </p>
      <div className="mt-6">
        <GoogleSignInButton callbackURL={callbackURL} />
      </div>
    </Frame>
  )
}

export function NotAllowed({ email }: { email: string }) {
  return (
    <Frame>
      <h1 className="text-xl font-bold">Budgy is invite-only</h1>
      <p className="mt-2 text-sm text-muted">{email} has no invitation.</p>
      <button
        type="button"
        onClick={() => void signOut().then(() => window.location.reload())}
        className="btn mt-6 min-h-11 w-full px-5 text-sm"
      >
        Use a different account
      </button>
    </Frame>
  )
}
