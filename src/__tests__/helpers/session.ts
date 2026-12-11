/**
 * A signed-in request for Better Auth's real session lookup: a `session` row
 * and the signed `better-auth.session_token` cookie its sign-in would set.
 * Google's OAuth round trip is the only part left out.
 */
import type { Database } from '@/lib/db'
import { session } from '@/lib/db/schema'

/** BETTER_AUTH_SECRET for tests: the env passed to getAuth must carry it. */
export const TEST_AUTH_SECRET = 'test-secret-for-better-auth-0123456789'

let n = 0

/** better-call's signed cookie value: `token.base64(HMAC-SHA256)`, URI-encoded. */
async function signed(value: string, secret: string) {
  const key = await crypto.subtle.importKey(
    'raw',
    new TextEncoder().encode(secret),
    { name: 'HMAC', hash: 'SHA-256' },
    false,
    ['sign'],
  )
  const mac = await crypto.subtle.sign(
    'HMAC',
    key,
    new TextEncoder().encode(value),
  )
  return encodeURIComponent(
    `${value}.${btoa(String.fromCharCode(...new Uint8Array(mac)))}`,
  )
}

/** Headers carrying a fresh session for `userId`. */
export async function sessionHeaders(
  db: Database,
  userId: string,
  secret = TEST_AUTH_SECRET,
): Promise<Headers> {
  const token = `token-${userId}-${++n}`
  const now = new Date()
  await db.insert(session).values({
    id: `session-${userId}-${n}`,
    token,
    userId,
    expiresAt: new Date(now.getTime() + 86_400_000),
    createdAt: now,
    updatedAt: now,
  })
  return new Headers({
    cookie: `better-auth.session_token=${await signed(token, secret)}`,
  })
}

/** Headers carrying the cookie for an existing session's token. */
export async function cookieFor(
  token: string,
  secret = TEST_AUTH_SECRET,
): Promise<Headers> {
  return new Headers({
    cookie: `better-auth.session_token=${await signed(token, secret)}`,
  })
}
