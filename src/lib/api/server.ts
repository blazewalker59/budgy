/** The phones you're signed in on, for the web's Household page. */

import { createServerFn } from '@tanstack/react-start'
import { and, desc, eq, isNull } from 'drizzle-orm'
import { z } from 'zod'
import { revokeDevice } from './devices'
import { requireMember } from '@/lib/auth/session'
import { getDb } from '@/lib/db'
import { deviceTokens } from '@/lib/db/schema'

export interface PhoneRow {
  id: string
  name: string
  lastUsedAt: string
}

/** Yours only, the last used first. */
export const getPhones = createServerFn({ method: 'GET' }).handler(
  async (): Promise<Array<PhoneRow>> => {
    const member = await requireMember()
    return getDb()
      .select({
        id: deviceTokens.id,
        name: deviceTokens.name,
        lastUsedAt: deviceTokens.lastUsedAt,
      })
      .from(deviceTokens)
      .where(
        and(
          eq(deviceTokens.memberId, member.id),
          isNull(deviceTokens.revokedAt),
        ),
      )
      .orderBy(desc(deviceTokens.lastUsedAt))
  },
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
