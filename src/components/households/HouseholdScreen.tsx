import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'
import { Phones } from './Phones'
import { HouseholdSettings } from './HouseholdSettings'
import { HOUSEHOLD_KEY, useHousehold } from '@/lib/households/useHousehold'
import {
  cancelHouseholdInvite,
  inviteToHousehold,
  removeHouseholdMember,
  transferHouseholdOwnership,
} from '@/lib/households/server'
import { SESSION_KEY, useSession } from '@/lib/ledger/useLedger'

export function HouseholdScreen() {
  const queryClient = useQueryClient()
  const session = useSession()
  const details = useHousehold()
  const [confirmation, setConfirmation] = useState<{
    action: 'remove' | 'transfer'
    id: string
    name: string
  } | null>(null)
  const refresh = async () => {
    await Promise.all([
      queryClient.invalidateQueries({ queryKey: HOUSEHOLD_KEY }),
      queryClient.invalidateQueries({ queryKey: SESSION_KEY }),
    ])
  }
  const manage = useMutation({
    mutationFn: (action: {
      action: 'remove' | 'transfer' | 'revoke'
      id: string
    }) => {
      if (action.action === 'revoke')
        return cancelHouseholdInvite({ data: { id: action.id } })
      if (action.action === 'transfer')
        return transferHouseholdOwnership({ data: { memberId: action.id } })
      return removeHouseholdMember({ data: { memberId: action.id } })
    },
    onSuccess: async () => {
      setConfirmation(null)
      await refresh()
    },
  })
  if (details.isPending)
    return (
      <p role="status" className="text-sm text-muted">
        Loading Household…
      </p>
    )
  if (details.isError)
    return (
      <p role="alert" className="text-sm text-over">
        {details.error.message}
      </p>
    )
  const { household, members, invites } = details.data
  const memberId =
    session.data?.status === 'member' ? session.data.member.id : null
  const owner = household.role === 'owner'
  const busy = manage.isPending
  return (
    <div className="mx-auto max-w-2xl space-y-7">
      <header>
        <h1 className="text-lg font-extrabold tracking-tight">
          {household.name}
        </h1>
      </header>
      <HouseholdSettings household={household} />
      <section className="space-y-3">
        <h2 className="head">Members</h2>
        <ul className="space-y-3">
          {members.map((member) => (
            <li
              key={member.id}
              className="flex flex-wrap items-center justify-between gap-2"
            >
              <div>
                <p className="text-sm font-semibold">
                  {member.name ?? (member.id === memberId ? 'You' : 'Member')}
                  {member.id === memberId ? ' (you)' : ''}
                </p>
                <p className="text-xs text-muted">
                  {member.email} ·{' '}
                  {member.role === 'owner' ? 'Owner' : 'Member'}
                </p>
              </div>
              {owner && member.role === 'member' && member.id !== memberId && (
                <div className="flex gap-2">
                  <button
                    type="button"
                    disabled={busy}
                    className="btn min-h-11 px-3 text-xs"
                    onClick={() =>
                      setConfirmation({
                        action: 'transfer',
                        id: member.id,
                        name: member.name ?? 'this person',
                      })
                    }
                  >
                    Make owner
                  </button>
                  <button
                    type="button"
                    disabled={busy}
                    className="min-h-11 rounded-full px-3 text-xs font-semibold text-over disabled:opacity-50"
                    onClick={() =>
                      setConfirmation({
                        action: 'remove',
                        id: member.id,
                        name: member.name ?? 'this person',
                      })
                    }
                  >
                    Remove
                  </button>
                </div>
              )}
            </li>
          ))}
        </ul>
        {confirmation && (
          <div className="space-y-2 rounded-xl border border-over p-3">
            <p className="text-sm">
              {confirmation.action === 'remove'
                ? `Remove ${confirmation.name}? They lose access and their agent tokens stop working. Their purchases and notes stay.`
                : `Make ${confirmation.name} the owner? You’ll stay in the Household but can’t manage invites or members.`}
            </p>
            <div className="flex gap-2">
              <button
                type="button"
                disabled={busy}
                className="btn-main min-h-11 px-4 text-sm"
                onClick={() => manage.mutate(confirmation)}
              >
                {manage.isPending ? 'Saving…' : 'Confirm'}
              </button>
              <button
                type="button"
                disabled={busy}
                className="btn min-h-11 px-4 text-sm"
                onClick={() => setConfirmation(null)}
              >
                Cancel
              </button>
            </div>
          </div>
        )}
      </section>
      {owner && (
        <section className="space-y-3">
          <h2 className="head">Invite someone</h2>
          <InviteForm onInvited={refresh} />
          {invites.length > 0 && (
            <ul className="space-y-2">
              {invites.map((pending) => (
                <li
                  key={pending.id}
                  className="flex items-center justify-between gap-2"
                >
                  <div>
                    <p className="text-sm">{pending.email}</p>
                    <p className="text-xs text-muted">
                      Expires {new Date(pending.expiresAt).toLocaleDateString()}
                    </p>
                  </div>
                  <button
                    type="button"
                    disabled={busy}
                    className="min-h-11 rounded-full px-3 text-xs font-semibold text-over disabled:opacity-50"
                    onClick={() =>
                      manage.mutate({ action: 'revoke', id: pending.id })
                    }
                  >
                    Revoke
                  </button>
                </li>
              ))}
            </ul>
          )}
        </section>
      )}
      {!owner && !members.some((m) => m.role === 'owner') && (
        <p role="status" className="text-sm text-muted">
          No owner yet, so no one can invite.
        </p>
      )}
      {manage.isError && (
        <p role="alert" className="text-sm text-over">
          {manage.error.message}
        </p>
      )}
      {memberId && <Phones memberId={memberId} />}
    </div>
  )
}

/**
 * An email-bound invitation link, made by an owner and shown once to copy
 * and send yourself (docs/adr/0008).
 */
export function InviteForm({ onInvited }: { onInvited?: () => Promise<void> }) {
  const [email, setEmail] = useState('')
  const [link, setLink] = useState<string | null>(null)
  const [copied, setCopied] = useState(false)
  const [copyError, setCopyError] = useState(false)
  const invite = useMutation({
    mutationFn: () => inviteToHousehold({ data: { email } }),
    onSuccess: async (created) => {
      setLink(`${window.location.origin}/join/${created.token}`)
      setCopied(false)
      setCopyError(false)
      setEmail('')
      await onInvited?.()
    },
  })
  return (
    <>
      <form
        className="flex flex-wrap gap-2"
        onSubmit={(e) => {
          e.preventDefault()
          invite.mutate()
        }}
      >
        <label className="sr-only" htmlFor="invite-email">
          Google account email
        </label>
        <input
          id="invite-email"
          className="field min-w-48 flex-1"
          type="email"
          required
          maxLength={254}
          value={email}
          onChange={(e) => setEmail(e.target.value)}
          placeholder="Their Google account’s email"
        />
        <button
          type="submit"
          disabled={invite.isPending || !email.trim()}
          className="btn-main min-h-11 px-4 text-sm"
        >
          {invite.isPending ? 'Creating…' : 'Create invite link'}
        </button>
      </form>
      {link && (
        <div role="status" className="space-y-2 border-t border-border pt-3">
          <p className="text-sm font-semibold">
            Copy this link now. It shows only once.
          </p>
          <input
            aria-label="Invitation link"
            readOnly
            value={link}
            className="field w-full text-xs"
            onFocus={(e) => e.target.select()}
          />
          <button
            type="button"
            className="btn min-h-11 px-4 text-sm"
            onClick={() =>
              void navigator.clipboard
                .writeText(link)
                .then(() => setCopied(true))
                .catch(() => setCopyError(true))
            }
          >
            {copied ? 'Copied' : 'Copy link'}
          </button>
          {copyError && (
            <p className="text-xs text-muted">
              Couldn’t copy. Select the link and copy it yourself.
            </p>
          )}
        </div>
      )}
      {invite.isError && (
        <p role="alert" className="text-sm text-over">
          {invite.error.message}
        </p>
      )}
    </>
  )
}
