/**
 * The iPhone app's sign-in (docs/adr/0017), in the shape of RFC 8252 with
 * PKCE (RFC 7636), as Sportsline does it:
 *
 *   1. The app opens the system's sign-in sheet at `GET /native/connect` with
 *      `redirect`, `state`, `name` and an S256 `code_challenge`.
 *   2. We check all of it, keep it in a signed cookie for five minutes, and go
 *      straight to the web's own Google sign-in, with Google's account chooser.
 *   3. Google returns through Better Auth to `/native/connect/complete` with a
 *      fresh session: the same person as on the web. The app is returned to
 *      with a one-use code.
 *   4. The app sends the code and its verifier to `POST /native/connect/token`,
 *      the only place its device token is ever sent.
 *
 * Any app could claim the `budgy:` scheme, so what comes back there is only a
 * code, worth nothing without the verifier the app that asked still holds.
 */

import { eq, sql } from 'drizzle-orm'
import type { CloudflareEnv, Database } from '@/lib/db'
import { createDevice } from '@/lib/api/devices'
import { getAuth } from '@/lib/auth/server'
import { dbFromD1 } from '@/lib/db'
import { user, verification } from '@/lib/db/schema'
import { errorCode } from '@/lib/errors'
import { canSignIn } from '@/lib/households/admission'
import { PALETTE } from '@/lib/palette'
import { overRateLimit } from '@/lib/rateLimit'
import { digestHex, randomToken } from '@/lib/secret'
import { BodyTooLarge, readLimited } from '@/lib/updates/http'

export const CONNECT_PATH = '/native/connect'
const COMPLETE_PATH = '/native/connect/complete'
const TOKEN_PATH = '/native/connect/token'
const DONE_PATH = '/native/connect/done'

/** How long a sign-in may take, from the app opening the sheet. */
const PENDING_MS = 5 * 60_000
/** How long the app has to redeem its code. */
const CODE_MS = 60_000

const COOKIE = 'bg_native_connect'

/**
 * Where the app is returned to: our own address, which iOS hands only to the
 * app it names (./appleAppSite.ts), or the app's scheme where iOS can't
 * confirm that. Matched whole, never as a pattern.
 */
export const PHONE_REDIRECTS: ReadonlyArray<string> = [
  `https://budgy.bid${DONE_PATH}`,
  'budgy://native/callback',
]

/** base64url of 32 bytes: a SHA-256 challenge, or one of our codes. */
const BYTES_32 = /^[\w-]{43}$/
/** RFC 7636's code verifier. */
const VERIFIER = /^[\w.~-]{43,128}$/
/** The app's own random value, echoed back: URL-safe, 8 to 256 chars. */
const STATE = /^[\w.~-]{8,256}$/

const hashToken = (text: string) => digestHex('SHA-256', text)

const validTarget = (redirect: string | null, challenge: string | null) =>
  redirect &&
  PHONE_REDIRECTS.includes(redirect) &&
  challenge &&
  BYTES_32.test(challenge)
    ? { redirect, challenge }
    : null

interface Pending {
  /** Becomes the device token's id: the request completes once. */
  id: string
  redirect: string
  challenge: string
  state: string
  name: string
  /** When it was made (ms). */
  at: number
}

/** A code's `verification.value`. The code itself is kept only as a hash. */
interface IssuedCode {
  memberId: string
  challenge: string
  stateHash: string
  name: string
  /** When the code stops working (ms); its row outlives it, below. */
  goodUntil: number
}

/** `verification.identifier`s; Better Auth's own start `auth-state:`. */
const codeKey = async (code: string) => `native-code:${await hashToken(code)}`

export async function serveNativeConnect(
  request: Request,
  env: CloudflareEnv,
): Promise<Response> {
  const url = new URL(request.url)
  if (url.pathname === TOKEN_PATH) return redeem(request, env)
  if (request.method !== 'GET') {
    return page(405, 'This page only opens from the Budgy app.', {
      allow: 'GET',
    })
  }
  // iOS takes this redirect for the app, so it's rarely seen. The address
  // may hold a code: nothing in it is read, repeated or sent on.
  if (url.pathname === DONE_PATH) {
    return page(200, 'Return to the Budgy app.', {
      'referrer-policy': 'no-referrer',
    })
  }
  try {
    return url.pathname === COMPLETE_PATH
      ? await complete(request, env, url)
      : await start(request, env, url)
  } catch (error) {
    console.error('native connect failed:', errorCode(error))
    return page(500, 'Something went wrong. Try signing in from the app again.')
  }
}

/** Step 2: check the request, keep it, and go to Google. */
async function start(
  request: Request,
  env: CloudflareEnv,
  url: URL,
): Promise<Response> {
  const challenge = url.searchParams.get('code_challenge')
  const method = url.searchParams.get('code_challenge_method')
  const target =
    method === 'S256'
      ? validTarget(url.searchParams.get('redirect'), challenge)
      : null
  const state = url.searchParams.get('state') ?? ''
  // A bad request never redirects anywhere: it can't be trusted to.
  if (!target || !STATE.test(state)) {
    return page(
      400,
      'This sign-in link isn’t valid. Start again from the Budgy app.',
    )
  }
  const pending: Pending = {
    id: crypto.randomUUID(),
    ...target,
    state,
    name: deviceName(url.searchParams.get('name')),
    at: Date.now(),
  }

  const auth = getAuth(env)
  const { headers, response } = await auth.api.signInSocial({
    body: {
      provider: 'google',
      callbackURL: COMPLETE_PATH,
      errorCallbackURL: COMPLETE_PATH,
      disableRedirect: true,
    },
    headers: request.headers,
    returnHeaders: true,
  })
  if (!response.url) throw new Error('Google sign-in gave no URL')
  // Google's account chooser every time, so it's clear which account
  // the app signs in as (the web app's own sign-in is unchanged).
  const google = new URL(response.url)
  google.searchParams.set('prompt', 'select_account')

  const out = new Headers({
    location: google.href,
    'cache-control': 'no-store',
  })
  // Better Auth's OAuth state cookie, and ours.
  for (const cookie of headers.getSetCookie()) out.append('set-cookie', cookie)
  out.append(
    'set-cookie',
    cookieHeader(url, await seal(env, pending), PENDING_MS / 1000),
  )
  return new Response(null, { status: 302, headers: out })
}

/** Step 3: signed in; hand the app its code. */
async function complete(
  request: Request,
  env: CloudflareEnv,
  url: URL,
): Promise<Response> {
  const pending = await unseal(env, readCookie(request, COOKIE))
  const clear = cookieHeader(url, '', 0)
  if (!pending || Date.now() - pending.at > PENDING_MS) {
    return page(
      400,
      'This sign-in has expired. Start again from the Budgy app.',
      { 'set-cookie': clear },
    )
  }
  const back = (params: Record<string, string>) => {
    const to = new URL(pending.redirect)
    for (const [k, v] of Object.entries({ ...params, state: pending.state }))
      to.searchParams.set(k, v)
    // Google's redirect can end in `#`, and WebKit carries a fragment through
    // redirects that have none, so a phone's app can be handed this address
    // with `#` on its end. Something the app ignores goes last, to take it: on
    // `state` it would fail the app's check.
    to.searchParams.set('end', '1')
    return new Response(null, {
      status: 302,
      headers: {
        location: to.href,
        'set-cookie': clear,
        'cache-control': 'no-store',
      },
    })
  }

  // Better Auth sends a failed or cancelled Google sign-in here as ?error=.
  if (url.searchParams.has('error')) return back({ error: 'access_denied' })

  const session = await getAuth(env).api.getSession({
    headers: request.headers,
  })
  // Only a session this sign-in made: an older one in the same browser
  // (the web app's) never stands in for choosing an account just now.
  const madeAt = session ? new Date(session.session.createdAt).getTime() : NaN
  if (!session?.user || !(madeAt >= pending.at - 1_000)) {
    return back({ error: 'access_denied' })
  }

  const db = dbFromD1(env.DB)
  // As the web's own sign-in is (src/lib/auth/session.ts).
  if (
    !session.user.emailVerified ||
    !(await canSignIn(db, session.user.email, env.ALLOWED_EMAILS))
  )
    return back({ error: 'not_allowed' })
  const code = await issueCode(db, session.user.id, pending)
  return code
    ? back({ code })
    : page(
        400,
        'This sign-in was already used. Start again from the Budgy app.',
        { 'set-cookie': clear },
      )
}

/**
 * A phone's one-use code, or null if this sign-in already had one. The row's
 * id is the request's, so of two completes at once only one gets a code. It's
 * kept, spent or not, for as long as the request could complete again; Better
 * Auth clears expired rows each time it reads the table.
 */
async function issueCode(
  db: Database,
  memberId: string,
  pending: Pending,
): Promise<string | null> {
  const code = randomToken()
  const goodUntil = Date.now() + CODE_MS
  const value: IssuedCode = {
    memberId,
    challenge: pending.challenge,
    stateHash: await hashToken(pending.state),
    name: pending.name,
    goodUntil,
  }
  const issued = await db
    .insert(verification)
    .values({
      id: pending.id,
      identifier: await codeKey(code),
      value: JSON.stringify(value),
      expiresAt: new Date(Math.max(goodUntil, pending.at + PENDING_MS)),
    })
    .onConflictDoNothing()
    .returning({ id: verification.id })
  return issued.length > 0 ? code : null
}

/** The largest redemption taken: a code, a verifier and a state. */
const MAX_REDEEM_BYTES = 2_048

/**
 * `POST /native/connect/token`: the app trades its code for a device
 * token, the only place that token is ever sent. Cookies are ignored, and
 * without CORS headers no other site's page can call it.
 */
async function redeem(request: Request, env: CloudflareEnv): Promise<Response> {
  if (request.method !== 'POST')
    return refusal(405, 'method_not_allowed', 'Only POST is served', {
      allow: 'POST',
    })
  const type = request.headers.get('content-type')?.split(';')[0]?.trim()
  if (type?.toLowerCase() !== 'application/json')
    return refusal(415, 'bad_request', 'Send application/json')
  try {
    const sent = redemption(await readLimited(request.body, MAX_REDEEM_BYTES))
    // Not a code of ours, whatever else it is: no need to look it up.
    if (!BYTES_32.test(sent.code)) return invalidCode()
    if (await overRateLimit(env.PHONE_RATE_LIMITER, request, null))
      return refusal(
        429,
        'rate_limited',
        'Too many sign-ins from here. Try again in a minute.',
        { 'retry-after': '60' },
      )
    const token = await tokenFor(env, sent)
    return token ? json(200, { token }) : invalidCode()
  } catch (error) {
    if (error instanceof BodyTooLarge)
      return refusal(413, 'bad_request', 'Request body too large')
    console.error('native connect failed:', errorCode(error))
    return refusal(500, 'internal', 'Something went wrong. Start again.')
  }
}

interface Redemption {
  code: string
  verifier: string
  state: string
}

/** The body's three strings; anything missing or odd is ''. */
function redemption(text: string): Redemption {
  let body: unknown = null
  try {
    body = JSON.parse(text)
  } catch {
    // Not JSON: no code in it.
  }
  const field = (name: string) => {
    const value = (body as Record<string, unknown> | null)?.[name]
    return typeof value === 'string' ? value : ''
  }
  return {
    code: field('code'),
    verifier: field('code_verifier'),
    state: field('state'),
  }
}

/** Spend the code and, if all of it matches, mint the phone's token. */
async function tokenFor(
  env: CloudflareEnv,
  sent: Redemption,
): Promise<string | null> {
  const db = dbFromD1(env.DB)
  // One statement both finds the code and spends it, so of any number of
  // requests at once a single one goes on. Spent before it's checked: a
  // stolen code gets one guess, not many.
  const row = await db
    .update(verification)
    .set({ identifier: sql`'native-spent:' || ${verification.id}` })
    .where(eq(verification.identifier, await codeKey(sent.code)))
    .returning({ id: verification.id, value: verification.value })
    .get()
  if (!row) return null
  const issued = JSON.parse(row.value) as IssuedCode
  const challenge = base64url(
    new Uint8Array(
      await crypto.subtle.digest('SHA-256', encoder.encode(sent.verifier)),
    ),
  )
  const matches =
    VERIFIER.test(sent.verifier) &&
    sameText(challenge, issued.challenge) &&
    sameText(await hashToken(sent.state), issued.stateHash)
  if (!matches || Date.now() >= issued.goodUntil) return null
  const member = await db
    .select({ id: user.id })
    .from(user)
    .where(eq(user.id, issued.memberId))
    .get()
  if (!member) return null
  return createDevice(db, {
    id: row.id,
    memberId: member.id,
    name: issued.name,
  })
}

/** Compare two texts of ours in a time that doesn't say where they differ. */
function sameText(a: string, b: string): boolean {
  if (a.length !== b.length) return false
  let diff = 0
  for (let i = 0; i < a.length; i++) diff |= a.charCodeAt(i) ^ b.charCodeAt(i)
  return diff === 0
}

function json(
  status: number,
  body: unknown,
  headers: Record<string, string> = {},
): Response {
  return Response.json(body, {
    status,
    headers: { 'cache-control': 'no-store', ...headers },
  })
}

/** An error in /api/v1's shape. */
function refusal(
  status: number,
  code: string,
  message: string,
  headers?: Record<string, string>,
): Response {
  return json(status, { error: { code, message } }, headers)
}

/** One answer for every code that doesn't work, so it can't say why. */
const invalidCode = () =>
  refusal(400, 'invalid_code', 'This sign-in has expired. Start again.')

/** What the app calls this phone. */
function deviceName(value: string | null): string {
  // eslint-disable-next-line no-control-regex
  const name = (value ?? '').replace(/[\u0000-\u001f\u007f]/g, '').trim()
  return name.slice(0, 60) || 'iPhone'
}

// ─── The signed cookie ──────────────────────────────────────────────────────

function cookieHeader(url: URL, value: string, maxAge: number): string {
  return [
    `${COOKIE}=${value}`,
    `Path=${CONNECT_PATH}`,
    `Max-Age=${maxAge}`,
    'HttpOnly',
    // Google's return is a top-level GET navigation: Lax still sends it.
    'SameSite=Lax',
    ...(url.protocol === 'https:' ? ['Secure'] : []),
  ].join('; ')
}

function readCookie(request: Request, name: string): string | null {
  for (const part of (request.headers.get('cookie') ?? '').split(';')) {
    const at = part.indexOf('=')
    if (at > 0 && part.slice(0, at).trim() === name)
      return part.slice(at + 1).trim()
  }
  return null
}

const encoder = new TextEncoder()

function base64url(bytes: Uint8Array): string {
  return btoa(String.fromCharCode(...bytes))
    .replaceAll('+', '-')
    .replaceAll('/', '_')
    .replaceAll('=', '')
}

function fromBase64url(text: string): Uint8Array<ArrayBuffer> {
  const b64 = text.replaceAll('-', '+').replaceAll('_', '/')
  return Uint8Array.from(atob(b64), (c) => c.charCodeAt(0))
}

function hmacKey(env: CloudflareEnv): Promise<CryptoKey> {
  return crypto.subtle.importKey(
    'raw',
    encoder.encode(`native-connect:${env.BETTER_AUTH_SECRET}`),
    { name: 'HMAC', hash: 'SHA-256' },
    false,
    ['sign', 'verify'],
  )
}

/** `payload.signature`, both base64url: readable, but not forgeable. */
async function seal(env: CloudflareEnv, pending: Pending): Promise<string> {
  const body = encoder.encode(JSON.stringify(pending))
  const signature = await crypto.subtle.sign('HMAC', await hmacKey(env), body)
  return `${base64url(body)}.${base64url(new Uint8Array(signature))}`
}

async function unseal(
  env: CloudflareEnv,
  value: string | null,
): Promise<Pending | null> {
  const [body, signature, extra] = value?.split('.') ?? []
  if (!body || !signature || extra !== undefined) return null
  try {
    const bytes = fromBase64url(body)
    const ok = await crypto.subtle.verify(
      'HMAC',
      await hmacKey(env),
      fromBase64url(signature),
      bytes,
    )
    if (!ok) return null
    const pending = JSON.parse(new TextDecoder().decode(bytes)) as Pending
    // Signed by us, but checked again as if it weren't.
    return validTarget(pending.redirect, pending.challenge) &&
      STATE.test(pending.state) &&
      typeof pending.id === 'string' &&
      typeof pending.at === 'number'
      ? pending
      : null
  } catch {
    return null
  }
}

// ─── The only page: when something's wrong, or done ──────────────────────────────────

function escapeHtml(text: string): string {
  return text
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;')
}

/** A theme's colors as CSS variables. */
function vars(theme: keyof typeof PALETTE): string {
  return `:root{${Object.entries(PALETTE[theme])
    .map(([name, color]) => `--${name}:${color}`)
    .join(';')}}`
}

/** A small page saying what went wrong. */
function page(
  status: number,
  message: string,
  headers: Record<string, string> = {},
): Response {
  const html = `<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="color-scheme" content="light dark">
<title>Budgy</title>
<style>
${vars('light')}
@media (prefers-color-scheme:dark){${vars('dark')}}
body{margin:0;min-height:100vh;display:grid;place-items:center;background:var(--background);color:var(--foreground);font:15px/1.5 Figtree,system-ui,sans-serif}
main{max-width:22rem;margin:1rem;padding:1.5rem;border-radius:16px;border:1px solid var(--border);background:var(--surface)}
h1{margin:0 0 .5rem;font-size:1.05rem;display:flex;align-items:center;gap:.5rem}
h1 svg{width:1.25rem;height:1.25rem;fill:none;stroke-width:8;stroke-linecap:round}
p{margin:0;color:var(--muted)}
</style></head>
<body><main><h1><svg viewBox="0 0 64 64" aria-hidden="true"><g transform="rotate(-90 32 32)"><circle cx="32" cy="32" r="24" stroke="var(--foreground)" stroke-dasharray="98.8 151"/><circle cx="32" cy="32" r="24" stroke="var(--accent)" stroke-dasharray="31 151" stroke-dashoffset="-110"/></g></svg>Budgy</h1><p>${escapeHtml(message)}</p></main></body></html>`
  return new Response(html, {
    status,
    headers: {
      'content-type': 'text/html; charset=utf-8',
      'cache-control': 'no-store',
      ...headers,
    },
  })
}
