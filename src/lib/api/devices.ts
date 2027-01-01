/**
 * The iPhones a person is signed in on (docs/adr/0017). A device token names
 * a person; whether they're still admitted, and which Household is theirs, is
 * looked up on every request. Neither `/mcp` nor the Shortcut upload takes
 * one, and the phone's API takes neither of theirs.
 */

import { and, asc, desc, eq, isNull, ne } from 'drizzle-orm'
import type { Database } from '@/lib/db'
import { deviceTokens, user } from '@/lib/db/schema'
import { authorizationBearer, digestHex, prefixedToken } from '@/lib/secret'

const TOKEN_PREFIX = 'bgp_'
const TOKEN_PATTERN = /^bgp_[A-Za-z0-9_-]{43}$/
/** Don't rewrite last_used_at more often than this: an open phone asks often. */
const TOUCH_EVERY_MS = 3_600_000
/** Phones a person has signed in at once; past it, the oldest is signed out. */
export const MAX_DEVICES = 5

export interface Device {
  id: string
  memberId: string
  memberName: string
  memberEmail: string
}

/** A well-formed device token from the request, or null. */
export function deviceBearer(request: Request): string | null {
  const token = authorizationBearer(
    request.headers.get('authorization'),
    TOKEN_PREFIX,
  )
  return token && TOKEN_PATTERN.test(token) ? token : null
}

/** Sign a phone in. `id` is the sign-in's own, so it can happen only once. */
export async function createDevice(
  db: Database,
  input: { id: string; memberId: string; name: string },
  now = new Date(),
): Promise<string> {
  const token = prefixedToken(TOKEN_PREFIX)
  const at = now.toISOString()
  await db.insert(deviceTokens).values({
    ...input,
    tokenHash: await digestHex('SHA-256', token),
    createdAt: at,
    lastUsedAt: at,
  })
  const others = await db
    .select({ id: deviceTokens.id })
    .from(deviceTokens)
    .where(
      and(
        eq(deviceTokens.memberId, input.memberId),
        isNull(deviceTokens.revokedAt),
        ne(deviceTokens.id, input.id),
      ),
    )
    .orderBy(asc(deviceTokens.lastUsedAt))
  for (const { id } of others.slice(
    0,
    Math.max(0, others.length + 1 - MAX_DEVICES),
  ))
    await revokeDevice(db, input.memberId, id, now)
  return token
}

/** Whose phone this is, or null if the token is unknown or signed out. */
export async function findDevice(
  db: Database,
  token: string,
  now = new Date(),
): Promise<Device | null> {
  const row = await db
    .select({
      id: deviceTokens.id,
      memberId: deviceTokens.memberId,
      lastUsedAt: deviceTokens.lastUsedAt,
      memberName: user.name,
      memberEmail: user.email,
      verified: user.emailVerified,
    })
    .from(deviceTokens)
    .innerJoin(user, eq(user.id, deviceTokens.memberId))
    .where(
      and(
        eq(deviceTokens.tokenHash, await digestHex('SHA-256', token)),
        isNull(deviceTokens.revokedAt),
      ),
    )
    .get()
  if (!row?.verified) return null
  if (now.getTime() - Date.parse(row.lastUsedAt) > TOUCH_EVERY_MS)
    await db
      .update(deviceTokens)
      .set({ lastUsedAt: now.toISOString() })
      .where(eq(deviceTokens.id, row.id))
  const { id, memberId, memberName, memberEmail } = row
  return { id, memberId, memberName, memberEmail }
}

export interface PhoneRow {
  id: string
  name: string
  lastUsedAt: string
}

/** A person's own phones, the last used first. */
export function listDevices(
  db: Database,
  memberId: string,
): Promise<Array<PhoneRow>> {
  return db
    .select({
      id: deviceTokens.id,
      name: deviceTokens.name,
      lastUsedAt: deviceTokens.lastUsedAt,
    })
    .from(deviceTokens)
    .where(
      and(eq(deviceTokens.memberId, memberId), isNull(deviceTokens.revokedAt)),
    )
    .orderBy(desc(deviceTokens.lastUsedAt))
}

/** Sign one of a person's phones out, at once. */
export async function revokeDevice(
  db: Database,
  memberId: string,
  id: string,
  now = new Date(),
): Promise<void> {
  await db
    .update(deviceTokens)
    .set({ revokedAt: now.toISOString() })
    .where(and(eq(deviceTokens.id, id), eq(deviceTokens.memberId, memberId)))
}
