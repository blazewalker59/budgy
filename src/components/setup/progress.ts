/**
 * Setup's steps as the Member sees them: their names
 * and every step's state for this Household right now.
 */
import { useMemo } from 'react'
import type { SetupStep, StepState } from '@/lib/model/setup'
import { useBook } from '@/lib/ledger/book'
import { useHousehold } from '@/lib/households/useHousehold'
import { useSession } from '@/lib/ledger/useLedger'
import { setupFinished, setupProgress } from '@/lib/model/setup'

export const STEP_COPY: Record<SetupStep, { title: string }> = {
  household: {
    title: 'Your Household',
  },
  partner: {
    title: 'Invite your partner',
  },
  categories: {
    title: 'Review categories',
  },
  connect: {
    title: 'Connect your money',
  },
  history: {
    title: 'Bring in history',
  },
  sort: {
    title: 'Categorize your spending',
  },
  pay: {
    title: 'Add your pay',
  },
  targets: {
    title: 'Set Targets',
  },
  bills: {
    title: 'Plan bills',
  },
}

const NONE: ReadonlyArray<string> = []

export interface Progress {
  steps: Array<StepState>
  finished: boolean
  /** Done or skipped. */
  settled: number
  /** The first step not done or skipped. */
  next: StepState | undefined
}

export function useSetupProgress(): Progress {
  const book = useBook()
  const session = useSession()
  const household = useHousehold()
  const owners =
    session.data?.status === 'member' ? session.data.household.owners : NONE
  const members = household.data?.members.length ?? 1
  const invites = household.data?.invites.length ?? 0
  return useMemo(() => {
    const steps = setupProgress(book.ix, book.today, book.ix.ledger.setup, {
      owners,
      members,
      invites,
    })
    return {
      steps,
      finished: setupFinished(steps),
      settled: steps.filter((s) => s.done || s.skipped).length,
      next: steps.find((s) => !s.done && !s.skipped),
    }
  }, [book, owners, members, invites])
}
