/** The iPhones you're signed in on, and signing one out (docs/adr/0017). */

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'
import { getPhones, signOutPhone } from '@/lib/api/server'
import { ConfirmPanel } from '@/components/shared/Confirm'

const PHONES_KEY = ['phones']

/** Nothing at all until there's a phone. */
export function Phones({ memberId }: { memberId: string }) {
  const queryClient = useQueryClient()
  const phones = useQuery({
    queryKey: [...PHONES_KEY, memberId],
    queryFn: () => getPhones(),
  })
  const [leaving, setLeaving] = useState<string | null>(null)
  const signOut = useMutation({
    mutationFn: (id: string) => signOutPhone({ data: { id } }),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: PHONES_KEY }),
  })
  if (!phones.data?.length) return null
  return (
    <section className="space-y-3 rounded-xl border border-border bg-surface p-3">
      <h2 className="text-sm font-bold">Your phones</h2>
      <ul className="space-y-3">
        {phones.data.map((p) => (
          <li key={p.id}>
            {leaving === p.id ? (
              <ConfirmPanel
                question={`Sign out ${p.name}?`}
                detail="It will need Google to sign in again."
                action="Sign out"
                onConfirm={() => {
                  signOut.mutate(p.id)
                  setLeaving(null)
                }}
                onCancel={() => setLeaving(null)}
              />
            ) : (
              <div className="flex items-center justify-between gap-2">
                <div>
                  <p className="text-sm font-semibold">{p.name}</p>
                  <p className="text-xs text-muted">
                    Last used {new Date(p.lastUsedAt).toLocaleDateString()}
                  </p>
                </div>
                <button
                  type="button"
                  disabled={signOut.isPending}
                  onClick={() => setLeaving(p.id)}
                  className="min-h-11 rounded-full border border-border px-3 text-xs font-semibold disabled:opacity-50"
                >
                  Sign out
                </button>
              </div>
            )}
          </li>
        ))}
      </ul>
      {signOut.isError && (
        <p role="alert" className="text-xs text-danger">
          {signOut.error.message}
        </p>
      )}
    </section>
  )
}
