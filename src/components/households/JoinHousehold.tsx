import { Link } from '@tanstack/react-router'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { HOUSEHOLD_INVITE_KEY } from '@/lib/households/useHousehold'
import { getHouseholdInvite, joinHousehold } from '@/lib/households/server'
import { useSession } from '@/lib/ledger/useLedger'
import { signOut } from '@/lib/auth/client'
import { Mark } from '@/components/shared/Mark'

export function JoinHousehold({ token }: { token: string }) {
  const queryClient = useQueryClient()
  const { data: session } = useSession()
  const member =
    session?.status === 'member' || session?.status === 'no-household'
      ? session.member
      : null
  const invite = useQuery({
    queryKey: [...HOUSEHOLD_INVITE_KEY, token, member?.id],
    queryFn: () => getHouseholdInvite({ data: { token } }),
    enabled: Boolean(member),
    retry: false,
  })
  const join = useMutation({
    mutationFn: () => joinHousehold({ data: { token } }),
    onSuccess: () => {
      queryClient.clear()
      window.location.replace('/')
    },
  })
  const alreadyJoined = session?.status === 'member'
  return (
    <main className="flex min-h-dvh items-center justify-center bg-background px-4">
      <section className="w-full max-w-sm space-y-4 py-8">
        <Mark size={44} />
        <h1 className="text-2xl font-extrabold">
          {invite.data ? `Join ${invite.data.name}` : 'Household invitation'}
        </h1>
        <p className="text-xs text-muted">Signed in as {member?.email}</p>
        {invite.isPending && (
          <p role="status" className="text-sm text-muted">
            Checking invitation…
          </p>
        )}
        {invite.isError && (
          <p role="alert" className="text-sm text-over">
            {invite.error.message}. Use the invited Google account, or ask for a
            new link.
          </p>
        )}
        {invite.data && (
          <>
            <p className="text-sm text-muted">
              Everyone in it can see and edit everything.
            </p>
            {alreadyJoined ? (
              <p role="alert" className="text-sm text-muted">
                You’re already in {session.household.name}.
              </p>
            ) : (
              <button
                type="button"
                disabled={join.isPending}
                onClick={() => join.mutate()}
                className="btn-main min-h-11 w-full px-5 text-sm"
              >
                {join.isPending ? 'Joining…' : 'Accept invitation'}
              </button>
            )}
          </>
        )}
        {join.isError && (
          <p role="alert" className="text-sm text-over">
            {join.error.message}
          </p>
        )}
        <button
          type="button"
          className="text-sm font-semibold text-accent"
          onClick={() =>
            void signOut().then(() => {
              queryClient.clear()
              window.location.reload()
            })
          }
        >
          Use a different Google account
        </button>
        {alreadyJoined && (
          <Link to="/" className="block text-sm font-semibold text-accent">
            Back to my Household
          </Link>
        )}
      </section>
    </main>
  )
}
