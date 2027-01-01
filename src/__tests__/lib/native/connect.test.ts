/**
 * The iPhone app's sign-in (/native/connect), on the real migrations. Better
 * Auth is a stand-in: signInSocial hands back a Google URL and its state
 * cookie; a session is the cookie `session=<id>` of a row in `sessions`.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { testDatabase } from '../../helpers/d1'
import type { DatabaseSync } from 'node:sqlite'
import type { CloudflareEnv } from '@/lib/db'
import { serveApiV1 } from '@/lib/api/v1'
import { serveNativeConnect } from '@/lib/native/connect'
import { serveAppleAppSite } from '@/lib/native/appleAppSite'

const auth = vi.hoisted(() => ({
  /** Signed-in sessions by cookie value. */
  sessions: new Map<
    string,
    { userId: string; createdAt: Date; email?: string }
  >(),
  signInCalls: [] as Array<unknown>,
}))

vi.mock('@/lib/auth/server', () => ({
  getAuth: () => ({
    api: {
      signInSocial: (options: unknown) => {
        auth.signInCalls.push(options)
        const headers = new Headers()
        headers.append(
          'set-cookie',
          'better-auth.state=abc; Path=/; HttpOnly; SameSite=Lax',
        )
        return Promise.resolve({
          headers,
          response: {
            url: 'https://accounts.google.com/o/oauth2/v2/auth?client_id=x&state=abc&prompt=consent',
            redirect: true,
          },
        })
      },
      getSession: ({ headers }: { headers: Headers }) => {
        const id = /(?:^|;\s*)session=([^;]+)/.exec(
          headers.get('cookie') ?? '',
        )?.[1]
        const session = id ? auth.sessions.get(id) : undefined
        return Promise.resolve(
          session
            ? {
                user: {
                  id: session.userId,
                  name: 'Sam',
                  email: session.email ?? 'sam@example.com',
                  emailVerified: true,
                },
                session: { id, createdAt: session.createdAt },
              }
            : null,
        )
      },
    },
  }),
}))

const BASE = 'https://budgy.bid'
const STATE = 'Zm9vYmFyYmF6cXV4MTIz'
const LINK = 'https://budgy.bid/native/connect/done'
const SCHEME = 'budgy://native/callback'
const VERIFIER = 'dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk'
// RFC 7636, appendix B: the challenge for that verifier.
const CHALLENGE = 'E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM'
const NOW = new Date('2026-12-05T12:00:00Z')

let sqlite: DatabaseSync
let env: CloudflareEnv

const serve = (request: Request) => serveNativeConnect(request, env)
const connectUrl = (params: Record<string, string>) =>
  `${BASE}/native/connect?${new URLSearchParams(params)}`

/** Start a sign-in, then sign in (a fresh session), then complete it. */
async function signIn(
  params: Record<string, string>,
  sessionAt = () => new Date(),
  email?: string,
) {
  const started = await serve(new Request(connectUrl(params)))
  const pending = started.headers
    .getSetCookie()
    .find((c) => c.startsWith('bg_native_connect='))!
    .split(';')[0]!
  const id = crypto.randomUUID()
  auth.sessions.set(id, { userId: 'u1', createdAt: sessionAt(), email })
  return {
    started,
    pending,
    complete: (extra = '') =>
      serve(
        new Request(`${BASE}/native/connect/complete${extra}`, {
          headers: { cookie: `${pending}; session=${id}` },
        }),
      ),
  }
}

const phone = (more: Record<string, string> = {}) => ({
  redirect: LINK,
  state: STATE,
  code_challenge: CHALLENGE,
  code_challenge_method: 'S256',
  name: 'iPhone',
  ...more,
})
const post = (body: unknown, init: RequestInit = {}, e = env) =>
  serveNativeConnect(
    new Request(`${BASE}/native/connect/token`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: typeof body === 'string' ? body : JSON.stringify(body),
      ...init,
    }),
    e,
  )
const redeem = (code: string, more: Record<string, unknown> = {}) =>
  post({ code, code_verifier: VERIFIER, state: STATE, ...more })
const codeOf = (res: Response) =>
  new URL(res.headers.get('location')!).searchParams.get('code')!
const newCode = async (more?: Record<string, string>) =>
  codeOf(await (await signIn(phone(more))).complete())
const count = (sql: string) => (sqlite.prepare(sql).get() as { n: number }).n
const tokens = () => count('SELECT count(*) n FROM device_tokens')
const codes = () =>
  count("SELECT count(*) n FROM verification WHERE identifier LIKE 'native-%'")

beforeEach(() => {
  vi.useFakeTimers({ now: NOW, toFake: ['Date'] })
  const made = testDatabase()
  sqlite = made.sqlite
  sqlite.exec('PRAGMA foreign_keys = ON')
  sqlite.exec(
    "INSERT INTO user (id,name,email,email_verified,created_at,updated_at) VALUES ('u1','Sam','sam@example.com',1,0,0)",
  )
  env = {
    DB: made.d1,
    BETTER_AUTH_SECRET: 'test-secret-test-secret-test-secret',
    ALLOWED_EMAILS: 'sam@example.com',
  } as CloudflareEnv
  auth.signInCalls.length = 0
  auth.sessions.clear()
})
afterEach(() => {
  sqlite.close()
  vi.useRealTimers()
  vi.restoreAllMocks()
})

describe('the iPhone app’s sign-in', () => {
  it.each([LINK, SCHEME])('signs in through %s', async (redirect) => {
    const log = vi.spyOn(console, 'error').mockImplementation(() => {})
    const { started, complete } = await signIn(phone({ redirect }))
    const google = new URL(started.headers.get('location')!)
    expect(google.host).toBe('accounts.google.com')
    expect(google.searchParams.get('prompt')).toBe('select_account')
    const cookie = started.headers
      .getSetCookie()
      .find((c) => c.startsWith('bg_native_connect='))
    for (const part of [
      /Path=\/native\/connect/,
      /Max-Age=300/,
      /HttpOnly/,
      /Secure/,
    ])
      expect(cookie).toMatch(part)

    const done = await complete()
    const back = done.headers.get('location')!
    const code = codeOf(done)
    expect(code).toMatch(/^[\w-]{43}$/)
    expect(back).toBe(`${redirect}?code=${code}&state=${STATE}&end=1`)
    // Nothing is made until the app redeems it.
    expect(tokens()).toBe(0)

    const res = await redeem(code)
    expect(res.status).toBe(200)
    expect(res.headers.get('cache-control')).toBe('no-store')
    expect(res.headers.get('set-cookie')).toBeNull()
    expect(res.headers.get('access-control-allow-origin')).toBeNull()
    const { token } = (await res.json()) as { token: string }

    const me = await serveApiV1(
      new Request(`${BASE}/api/v1/me`, {
        headers: { authorization: `Bearer ${token}` },
      }),
      env,
    )
    expect(await me.json()).toEqual({
      name: 'Sam',
      email: 'sam@example.com',
      household: null,
      joins: true,
      starts: true,
    })

    // The token and verifier are nowhere but that answer and the app; the
    // code is only in the redirect.
    const kept = JSON.stringify([
      sqlite.prepare('SELECT * FROM verification').all(),
      sqlite.prepare('SELECT * FROM device_tokens').all(),
      log.mock.calls,
      started.headers.get('location'),
      started.headers.getSetCookie(),
    ])
    for (const secret of [token, VERIFIER, code])
      expect(kept).not.toContain(secret)
    expect(back).not.toContain(token)
  })

  it('turns away an account Budgy doesn’t admit', async () => {
    env.ALLOWED_EMAILS = 'someone@example.com'
    const { complete } = await signIn(phone())
    const back = new URL((await complete()).headers.get('location')!)
    expect(back.searchParams.get('error')).toBe('not_allowed')
    expect(codes()).toBe(0)
  })

  it('takes only its two redirects, with an S256 challenge', async () => {
    const refused: Array<Record<string, string>> = [
      { redirect: LINK, state: STATE },
      phone({ code_challenge: '' }),
      phone({ code_challenge: CHALLENGE.slice(1) }),
      phone({ code_challenge_method: 'plain' }),
      { redirect: LINK, state: STATE, code_challenge: CHALLENGE },
      ...['', 'short', 'has space in it', 'a'.repeat(257)].map((state) =>
        phone({ state }),
      ),
      ...[
        '',
        'http://127.0.0.1:53682/callback',
        'https://evil.example/native/connect/done',
        'https://www.budgy.bid/native/connect/done',
        'https://budgy.bid.evil.example/native/connect/done',
        'http://budgy.bid/native/connect/done',
        `${LINK}/`,
        `${LINK}?x=1`,
        `${LINK}#x`,
        'https://user@budgy.bid/native/connect/done',
        'https://budgy.bid/native/connect/../connect/done',
        'budgy://native/callback/',
        'Budgy://native/callback',
      ].map((redirect) => phone({ redirect })),
    ]
    for (const params of refused) {
      const res = await serve(new Request(connectUrl(params)))
      expect(res.status, JSON.stringify(params)).toBe(400)
      expect(res.headers.get('location')).toBeNull()
      expect(res.headers.getSetCookie()).toEqual([])
    }
    expect(auth.signInCalls).toHaveLength(0)
  })

  it('refuses a missing or forged request', async () => {
    const { pending } = await signIn(phone())
    const [data, signature] = pending.split('=')[1]!.split('.')
    const forged = btoa(
      JSON.stringify({
        id: 'x',
        at: Date.now(),
        state: STATE,
        name: 'x',
        redirect: SCHEME,
        challenge: CHALLENGE,
      }),
    )
    const session = [...auth.sessions.keys()][0]
    for (const cookie of [
      '',
      `${forged}.${signature}`,
      `${data}.`,
      `${data}.AAAA`,
    ]) {
      const res = await serve(
        new Request(`${BASE}/native/connect/complete`, {
          headers: {
            cookie: `bg_native_connect=${cookie}; session=${session}`,
          },
        }),
      )
      expect(res.status, cookie).toBe(400)
      expect(res.headers.get('location')).toBeNull()
    }
  })

  it('gives twenty redemptions at once one token', async () => {
    const code = await newCode()
    const all = await Promise.all(
      Array.from({ length: 20 }, () => redeem(code)),
    )
    expect(all.filter((r) => r.status === 200)).toHaveLength(1)
    expect(all.filter((r) => r.status === 400)).toHaveLength(19)
    expect(tokens()).toBe(1)
  })

  it('works for a minute', async () => {
    const early = await newCode()
    vi.setSystemTime(NOW.getTime() + 59_000)
    expect((await redeem(early)).status).toBe(200)

    vi.setSystemTime(NOW)
    const late = await newCode()
    vi.setSystemTime(NOW.getTime() + 61_000)
    expect((await redeem(late)).status).toBe(400)
    expect(tokens()).toBe(1)
  })

  it('spends the code on any attempt, right or wrong', async () => {
    for (const wrong of [
      { code_verifier: 'A'.repeat(43) },
      { code_verifier: 'short' },
      { code_verifier: undefined },
      { code_verifier: CHALLENGE },
      { state: `${STATE}x` },
      { state: undefined },
    ]) {
      const code = await newCode()
      expect((await redeem(code, wrong)).status).toBe(400)
      expect((await redeem(code)).status).toBe(400)
    }
    expect(tokens()).toBe(0)
  })

  it('ties a code to its own sign-in', async () => {
    const other = 'z'.repeat(43)
    const challenge = Buffer.from(
      await crypto.subtle.digest('SHA-256', new TextEncoder().encode(other)),
    ).toString('base64url')
    const mine = await newCode()
    const theirs = await newCode({
      state: 'another-state',
      code_challenge: challenge,
    })
    expect(
      (await redeem(mine, { code_verifier: other, state: 'another-state' }))
        .status,
    ).toBe(400)
    expect((await redeem(theirs)).status).toBe(400)
    expect(tokens()).toBe(0)
  })

  it('answers every code that fails in the same words', async () => {
    const spent = await newCode()
    await redeem(spent)
    const expired = await newCode()
    vi.setSystemTime(NOW.getTime() + 61_000)
    const answers = [
      await redeem('A'.repeat(43)),
      await redeem(spent),
      await redeem(expired),
      await redeem(await newCode(), { code_verifier: 'A'.repeat(43) }),
      await redeem(await newCode(), { state: 'someone-elses' }),
      await redeem('not a code'),
      await post('{not json'),
      await post('null'),
      await post({}),
    ]
    const said = await Promise.all(
      answers.map(async (r) =>
        JSON.stringify([r.status, [...r.headers], await r.text()]),
      ),
    )
    expect(new Set(said).size).toBe(1)
    expect(JSON.parse(said[0]!)[0]).toBe(400)
    expect(JSON.parse(JSON.parse(said[0]!)[2])).toEqual({
      error: {
        code: 'invalid_code',
        message: 'This sign-in has expired. Start again.',
      },
    })
  })

  it('completes each sign-in once, whatever became of its code', async () => {
    const complete = async (after: (code: string) => Promise<unknown>) => {
      const made = await signIn(phone())
      await after(codeOf(await made.complete()))
      const again = await made.complete()
      expect(again.status).toBe(400)
      expect(again.headers.get('location')).toBeNull()
    }
    await complete(() => Promise.resolve())
    await complete((code) => redeem(code))
    await complete((code) => redeem(code, { state: 'wrong-state' }))
    // Expired, and Better Auth has since cleared what it may.
    await complete(() => {
      vi.setSystemTime(NOW.getTime() + 90_000)
      sqlite.exec(`DELETE FROM verification WHERE expires_at < ${Date.now()}`)
      return Promise.resolve()
    })
  })

  it('gives two completes at once one code', async () => {
    const { complete } = await signIn(phone())
    const both = await Promise.all([complete(), complete()])
    expect(both.map((r) => r.status).sort()).toEqual([302, 400])
    expect(codes()).toBe(1)
  })

  it('can’t redeem Better Auth’s own rows', async () => {
    sqlite.exec(
      `INSERT INTO verification (id,identifier,value,expires_at) VALUES ('ba','auth-state:${'s'.repeat(43)}','{}',${Date.now() + 60_000})`,
    )
    const before = sqlite.prepare('SELECT * FROM verification').all()
    for (const code of ['s'.repeat(43), `auth-state:${'s'.repeat(43)}`])
      expect((await redeem(code)).status).toBe(400)
    expect(sqlite.prepare('SELECT * FROM verification').all()).toEqual(before)
  })

  it('tells the app when Google is cancelled, issuing nothing', async () => {
    const { complete } = await signIn(phone({ redirect: SCHEME }))
    const res = await complete('?error=access_denied')
    expect(res.headers.get('location')).toBe(
      `${SCHEME}?error=access_denied&state=${STATE}&end=1`,
    )
    expect(codes()).toBe(0)
  })

  it('needs a session made by this sign-in', async () => {
    const { complete } = await signIn(
      phone(),
      () => new Date(NOW.getTime() - 60_000),
    )
    const back = new URL((await complete()).headers.get('location')!)
    expect(back.searchParams.get('error')).toBe('access_denied')
    expect(back.searchParams.has('code')).toBe(false)
    expect(codes()).toBe(0)
  })

  it('takes only a small JSON POST, and no notice of cookies', async () => {
    const get = await serve(new Request(`${BASE}/native/connect/token`))
    expect(get.status).toBe(405)
    expect(get.headers.get('allow')).toBe('POST')
    for (const type of ['text/plain', 'application/x-www-form-urlencoded'])
      expect(
        (await post({}, { headers: { 'content-type': type } })).status,
      ).toBe(415)
    expect((await post({ code: 'x'.repeat(2_048) })).status).toBe(413)

    const { complete, pending } = await signIn(phone())
    const code = codeOf(await complete())
    const cookies = {
      headers: {
        'content-type': 'application/json; charset=utf-8',
        cookie: `${pending}; session=whoever`,
      },
    }
    const wrong = await post({ code: 'A'.repeat(43) }, cookies)
    expect(wrong.status).toBe(400)
    const res = await post(
      { code, code_verifier: VERIFIER, state: STATE },
      cookies,
    )
    expect(res.status).toBe(200)
    expect(res.headers.get('set-cookie')).toBeNull()
  })

  it('names our app to Apple, and nothing when it isn’t set right', async () => {
    const id = 'ABCDE12345.bid.budgy.phone'
    const res = serveAppleAppSite({ IOS_APP_IDS: id })
    expect(res.headers.get('content-type')).toBe('application/json')
    expect(await res.json()).toEqual({
      webcredentials: { apps: [id] },
      // Invitations only: the browser keeps every other link.
      applinks: {
        details: [{ appIDs: [id], components: [{ '/': '/join/*' }] }],
      },
    })
    for (const bad of [undefined, '', 'bid.budgy.phone', `${id},oops`])
      expect(serveAppleAppSite({ IOS_APP_IDS: bad }).status).toBe(404)
  })
})
