/** Setup's steps on the iPhone, each done or not as the web has it
 * (docs/adr/0013, 0017). */
import { z } from 'zod'
import type { Book } from '@/lib/model/book'
import type { HouseholdDatabase } from '@/lib/households/scope'
import type { Household, HouseholdActor } from '@/lib/households/service'
import { householdDetails } from '@/lib/households/service'
import { loadSetup } from '@/lib/ledger/setup'
import { SETUP_STEPS, setupFinished, setupProgress } from '@/lib/model/setup'

export const setupMark = z.union([
  z.object({
    step: z.enum(SETUP_STEPS),
    mark: z.enum(['skipped', 'done']).nullable(),
  }),
  z.object({ dismissed: z.boolean() }),
])

export async function setupView(
  scope: HouseholdDatabase,
  book: Book,
  household: Household,
  actor: HouseholdActor,
) {
  const [{ members, invites }, marks] = await Promise.all([
    householdDetails(scope, actor),
    loadSetup(scope),
  ])
  const steps = setupProgress(book.ix, book.today, marks, {
    owners: household.owners,
    members: members.length,
    invites: invites.length,
  })
  return {
    steps,
    finished: setupFinished(steps),
    /** Put away: it isn't on Overview any more. */
    dismissed: marks.dismissed,
  }
}
export type SetupView = Awaited<ReturnType<typeof setupView>>
