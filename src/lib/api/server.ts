/** The phones you're signed in on, for the web's Household page. */

import { createServerFn } from '@tanstack/react-start'
import { z } from 'zod'
import { listDevices, revokeDevice } from './devices'
import type { PhoneRow } from './devices'
import { requireMember } from '@/lib/auth/session'
import { getDb } from '@/lib/db'

/** Yours only, the last used first. */
export const getPhones = createServerFn({ method: 'GET' }).handler(
  async (): Promise<Array<PhoneRow>> =>
    listDevices(getDb(), (await requireMember()).id),
)

/** Sign one of your phones out, at once. */
export const signOutPhone = createServerFn({ method: 'POST' })
  .validator((data: { id: string }) =>
    z.object({ id: z.string().min(1).max(64) }).parse(data),
  )
  .handler(async ({ data }) => {
    const member = await requireMember()
    await revokeDevice(getDb(), member.id, data.id)
  })
