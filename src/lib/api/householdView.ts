/** Who's in the Household and how it's set up, as the phone shows it: the
 * same as the web's Household page (docs/adr/0017). */

import { listDevices } from './devices'
import type { Device } from './devices'
import type { Database } from '@/lib/db'
import type { HouseholdDatabase } from '@/lib/households/scope'
import type { HouseholdActor } from '@/lib/households/service'
import { JOINT, timeZones, zoneLabel } from '@/lib/households/basics'
import { householdDetails } from '@/lib/households/service'

export type HouseholdView = Awaited<ReturnType<typeof householdView>>

/** A phone's person, for the Household's own checks. `findDevice` answers
 * only for a verified one. */
export const actorOf = (device: Device): HouseholdActor => ({
  id: device.memberId,
  email: device.memberEmail,
  emailVerified: true,
})

export async function householdView(
  db: Database,
  scope: HouseholdDatabase,
  device: Device,
) {
  const { household, members, invites } = await householdDetails(
    scope,
    actorOf(device),
  )
  const phones = await listDevices(db, device.memberId)
  return {
    basics: {
      name: household.name,
      timeZone: household.timeZone,
      people: household.owners.filter((o) => o !== JOINT),
    },
    zone: zoneLabel(household.timeZone),
    /** Whether this person may say who's in it, from a phone. */
    manage: household.role === 'owner',
    members: members.map((m) => ({
      id: m.id,
      name: m.name ?? 'Member',
      email: m.email ?? '',
      owner: m.role === 'owner',
      you: m.id === device.memberId,
    })),
    /** The owner's only. */
    invites: invites.map((i) => ({
      id: i.id,
      email: i.email,
      expires: i.expiresAt.toISOString(),
    })),
    /** This person's own. */
    phones: phones.map((p) => ({ ...p, here: p.id === device.id })),
  }
}

/** Every time zone a Household may use, as the web names them. */
export const zonesView = () => ({
  zones: timeZones()
    .map((id) => ({ id, name: zoneLabel(id) }))
    .sort((a, b) => a.name.localeCompare(b.name)),
})
