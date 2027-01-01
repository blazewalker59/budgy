/**
 * `/api/v1`: what the iPhone app reads and changes (docs/adr/0017).
 *
 * Reads answer with finished views, worked out by the model code the web's
 * screens use. Changes go through the same functions as the web's, say what
 * the person saw (`was`), and answer with the Household's new totals.
 *
 * Every read has an ETag made of the Household's change number and its day,
 * so a phone that has the newest gets an empty 304.
 */

import { eq } from 'drizzle-orm'
import { z } from 'zod'
import { accountsView } from './accountsView'
import { agentInput, agentsView, dropAgent, makeAgent } from './agents'
import { BANKS, banksView } from './banks'
import { actorOf, householdView, zonesView } from './householdView'
import { planView } from './planView'
import { deviceBearer, findDevice, revokeDevice } from './devices'
import { setupMark, setupView } from './setupView'
import {
  MAX_UPLOAD_BODY,
  dropShortcut,
  fileInput,
  makeShortcut,
  saveFileInput,
  takeFile,
  tokenInput,
  updatesView,
} from './updates'
import {
  PERIODS,
  categoryView,
  filtersView,
  overviewView,
  purchaseRow,
  purchasesView,
  rulesView,
  sortView,
  spendingView,
} from './views'
import type { Device } from './devices'
import type { CloudflareEnv, Database } from '@/lib/db'
import type { HouseholdDatabase } from '@/lib/households/scope'
import type { Household, HouseholdActor } from '@/lib/households/service'
import type { Book } from '@/lib/model/book'
import type { Lens } from '@/lib/model/lens'
import { dbFromD1 } from '@/lib/db'
import { householdRevs } from '@/lib/db/schema'
import { ChangedError, errorCode, isUserError } from '@/lib/errors'
import { MAX_PEOPLE, MAX_PERSON } from '@/lib/households/basics'
import {
  canCreateHousehold,
  canSignIn,
  canUseHousehold,
} from '@/lib/households/admission'
import {
  findMemberHousehold,
  requireHousehold,
} from '@/lib/households/membership'
import {
  acceptInvite,
  createHousehold,
  createInvite,
  previewInvite,
  removeMember,
  revokeInvite,
  transferOwnership,
} from '@/lib/households/service'
import {
  dismissSuggestion,
  loadLedger,
  moveTransaction,
  noteTransaction,
} from '@/lib/ledger/queries'
import {
  deleteCategory,
  hideCategory,
  renameCategory,
} from '@/lib/ledger/categories'
import {
  fileMoneyInSeen,
  removeAccount,
  removePaySchedule,
  removePlannedExpense,
  saveAccountSeen,
  saveBalanceSeen,
  saveBaselineSeen,
  saveCategoryKind,
  saveHouseholdSeen,
  saveLabelSeen,
  saveLensSeen,
  savePaySchedule,
} from '@/lib/ledger/checked'
import { deleteLabel } from '@/lib/ledger/labels'
import { removeStarting } from '@/lib/ledger/accounts'
import {
  fileBankCategory,
  listBankCategories,
} from '@/lib/ledger/bankCategories'
import { keepBoth, mergeDuplicate } from '@/lib/ledger/duplicates'
import { savePlannedExpense } from '@/lib/ledger/plans'
import { saveTarget } from '@/lib/ledger/targets'
import { payInput } from '@/lib/model/pay'
import { restoreMoves, saveStoreRule } from '@/lib/ledger/storeRules'
import { listMoneyIn } from '@/lib/moneyIn/service'
import { MAX_BALANCE_CENTS, accountInput } from '@/lib/model/accounts'
import { labelInput, labelName } from '@/lib/model/labels'
import { saveSetup } from '@/lib/ledger/setup'
import { MONEY_IN_USES } from '@/lib/model/moneyIn'
import { buildBook } from '@/lib/model/book'
import { today } from '@/lib/model/dates'
import { bankKey } from '@/lib/import/bankCategories'
import { ANY_SOURCE, everyTxn } from '@/lib/model/ledger'
import { suggestionKey } from '@/lib/model/rules'
import { suggester } from '@/lib/model/suggest'
import { readLens, savedLensInput } from '@/lib/model/lens'
import { overRateLimit } from '@/lib/rateLimit'
import { BodyTooLarge, readLimited } from '@/lib/updates/http'

export const API_PREFIX = '/api/v1/'
/**
 * Raised whenever a read is added, grows or is worked out anew: a phone that has the
 * newest tag asks for nothing, so without this it goes on without the new
 * read until the Household next changes something.
 */
const VIEWS = 3
const MAX_BODY_BYTES = 256 * 1024

class Refusal extends Error {
  constructor(
    readonly status: number,
    readonly code: string,
    message: string,
    readonly extra: Record<string, unknown> = {},
  ) {
    super(message)
  }
}

export async function serveApiV1(
  request: Request,
  env: CloudflareEnv,
): Promise<Response> {
  try {
    return await answer(request, env)
  } catch (error) {
    if (error instanceof Refusal)
      return json(error.status, {
        error: { code: error.code, message: error.message, ...error.extra },
      })
    if (error instanceof ChangedError)
      return json(409, {
        error: { code: 'changed', message: error.message, now: error.now },
      })
    if (isUserError(error))
      return json(400, { error: { code: 'refused', message: error.message } })
    // The kind only: a query failure's message repeats its bound values.
    console.error('api v1 failed:', errorCode(error))
    return json(500, {
      error: { code: 'internal', message: 'Something went wrong. Try again.' },
    })
  }
}

function json(status: number, data: unknown, etag?: string): Response {
  return Response.json(data, {
    status,
    headers: {
      'cache-control': 'private, no-store',
      ...(etag ? { etag } : {}),
      ...(status === 401 ? { 'www-authenticate': 'Bearer realm="budgy"' } : {}),
    },
  })
}

interface Caller {
  device: Device
  household: Household | null
}

/** The same checks a browser's session gets (src/lib/auth/session.ts). */
async function signedInPhone(
  db: Database,
  env: CloudflareEnv,
  token: string | null,
): Promise<Caller> {
  const device = token ? await findDevice(db, token) : null
  if (!device) throw new Refusal(401, 'signed_out', 'Sign in to Budgy.')
  const { memberEmail } = device
  const household = await findMemberHousehold(db, device.memberId)
  if (
    !(await canSignIn(db, memberEmail, env.ALLOWED_EMAILS)) ||
    (household &&
      !(await canUseHousehold(
        db,
        memberEmail,
        household.id,
        env.ALLOWED_EMAILS,
      )))
  )
    throw new Refusal(403, 'not_allowed', 'This account can’t use Budgy.')
  return { device, household }
}

async function answer(request: Request, env: CloudflareEnv): Promise<Response> {
  const url = new URL(request.url)
  const origin = request.headers.get('origin')
  if (origin && origin !== url.origin)
    throw new Refusal(403, 'forbidden', 'Not from here.')
  const token = deviceBearer(request)
  if (await overRateLimit(env.PHONE_RATE_LIMITER, request, token))
    throw new Refusal(429, 'busy', 'Too many requests. Try again in a minute.')
  const db = dbFromD1(env.DB)
  const { device, household } = await signedInPhone(db, env, token)

  const route = `${request.method} ${url.pathname.slice(API_PREFIX.length)}`
  if (route === 'GET me')
    return json(200, {
      name: device.memberName,
      email: device.memberEmail,
      household: household && { id: household.id, name: household.name },
      joins: true,
      /** May start a Household of their own, without an invitation. */
      starts:
        !household &&
        (await canCreateHousehold(db, device.memberEmail, env.ALLOWED_EMAILS)),
    })
  if (route === 'DELETE me/device') {
    await revokeDevice(db, device.memberId, device.id)
    return json(200, {})
  }
  const actor = actorOf(device)
  const tokenIn = async () =>
    check(z.object({ token: z.string().max(64) }), await body(request)).token
  if (route === 'POST join/look') {
    const { name } = await previewInvite(db, actor, await tokenIn())
    return json(200, { name })
  }
  if (route === 'POST join') {
    const { id, name } = await acceptInvite(db, actor, await tokenIn())
    return json(200, { household: { id, name } })
  }
  // Starting a Household asks for its time zone before there is one.
  if (route === 'GET household/zones') return json(200, zonesView())
  if (route === 'POST household/start') {
    const { name, ...basics } = check(startInput, await body(request))
    const { id } = await createHousehold(
      db,
      actor,
      name,
      env.ALLOWED_EMAILS,
      basics,
    )
    return json(200, { household: { id, name } })
  }
  if (!household)
    throw new Refusal(403, 'no_household', 'You’re not in a Household yet.')
  const scope = await requireHousehold(db, device.memberId, household.id)

  // Who's in it isn't the Ledger's, so the change number says nothing of it.
  if (route === 'GET household')
    return json(200, await householdView(db, scope, device))
  if (route === 'POST phones/sign-out') {
    const { id } = check(
      z.object({ id: z.string().min(1).max(64) }),
      await body(request),
    )
    await revokeDevice(db, device.memberId, id)
    return json(200, await householdView(db, scope, device))
  }

  const people = MEMBERS[route]
  if (people) {
    const extra = await people(scope, actor, await body(request), url.origin)
    const view = await householdView(db, scope, device)
    return json(200, extra ? { ...extra, household: view } : view)
  }
  // Nor are bank connections. What a sync brings in is.
  if (route === 'GET banks') return json(200, await banksView(scope, env))
  const banks = BANKS[route]
  if (banks) {
    const sent = check(banks.input, await body(request)) as never
    const caller = { scope, env, email: device.memberEmail }
    const extra = await banks.run(caller, sent)
    return json(200, { ...extra, banks: await banksView(scope, env) })
  }

  const own = OWN[route]
  if (own) {
    const sent = request.method === 'POST' ? await body(request, route) : null
    const book = async () =>
      buildBook(await loadLedger(scope), today(household.timeZone))
    const caller = { scope, household, actor, origin: url.origin, book }
    return json(200, await own(caller, sent))
  }

  const read = READS[route]
  if (read) {
    const day = today(household.timeZone)
    // Before the Ledger is read: a change in between is asked for again.
    const etag = await currentTag(scope, day)
    if (sameTag(request.headers.get('if-none-match'), etag))
      return new Response(null, {
        status: 304,
        headers: { etag, 'cache-control': 'private, no-store' },
      })
    const load = async () => buildBook(await loadLedger(scope), day)
    return json(200, await read(load, url.searchParams, household, scope), etag)
  }

  const change = CHANGES[route]
  if (!change) throw new Refusal(404, 'not_found', 'There’s nothing here.')
  const { extra, about } = await change(
    scope,
    await body(request, route),
    device.memberEmail,
  )
  // The change may have been to the Household's own day or people.
  const now = (await findMemberHousehold(db, device.memberId)) ?? household
  const day = today(now.timeZone)
  const etag = await currentTag(scope, day)
  const book = buildBook(await loadLedger(scope), day)
  return json(
    200,
    {
      ...after(book, now, about),
      ...('accounts' in about && {
        accounts: accountsView(book, await listMoneyIn(scope), now.owners),
      }),
      ...extra,
      tag: etag,
    },
    etag,
  )
}

/**
 * Weak from the start. Cloudflare weakens a strong one on any answer it
 * compresses and leaves it on one too small to, so a phone reading both
 * would take one moment for two and never have a whole budget.
 */
async function currentTag(scope: HouseholdDatabase, day: string) {
  const row = await scope
    .select({ rev: householdRevs.rev })
    .from(householdRevs)
    .where(eq(householdRevs.householdId, scope.householdId))
    .get()
  return `W/"${VIEWS}.${row?.rev ?? 0}.${day}"`
}

/** Weak or not, it's the same moment: phones have kept both. */
function sameTag(sent: string | null, tag: string) {
  return sent?.replace(/^W\//, '') === tag.replace(/^W\//, '')
}

// ─── Reads ───────────────────────────────────────────────────────────────

type Read = (
  book: () => Promise<Book>,
  query: URLSearchParams,
  household: Household,
  scope: HouseholdDatabase,
) => Promise<unknown>

const MONTH = z.string().regex(/^\d{4}-(0[1-9]|1[0-2])$/)

/** `lens` is a Lens as JSON; none is everything. */
function lensIn(query: URLSearchParams): Lens {
  let lens: unknown
  try {
    lens = JSON.parse(query.get('lens') ?? '{}')
  } catch {
    throw new Refusal(400, 'bad_request', 'That filter can’t be read.')
  }
  return readLens(check(z.record(z.string(), z.unknown()), lens))
}

const READS: Partial<Record<string, Read>> = {
  /** Is there anything new? An open phone asks every few seconds. */
  'GET changes': () => Promise.resolve({}),

  'GET overview': async (book, query, { owners }) => {
    const month = query.get('month') ?? undefined
    if (month !== undefined) check(MONTH, month)
    return overviewView(await book(), { month, owners, lens: lensIn(query) })
  },

  /** Spending's charts, through `lens` over `period`. */
  'GET spending': async (book, query) => {
    const month = query.get('month') ?? undefined
    if (month !== undefined) check(MONTH, month)
    const period = check(z.enum(PERIODS), query.get('period') ?? '3')
    return spendingView(await book(), { lens: lensIn(query), period, month })
  },

  /** What's typed in Search, as filters. */
  'GET filters': async (book, query) =>
    filtersView(await book(), check(z.string().max(200), query.get('q') ?? '')),

  /** The Stores behind one Category. */
  'GET category': async (book, query) =>
    categoryView(await book(), check(NAME, query.get('name'))),

  'GET sort': async (book) => sortView(await book()),

  'GET rules': async (book) => rulesView(await book()),

  /** `person`: their typical months against the Household's Targets. */
  'GET plan': async (book, query) =>
    planView(
      await book(),
      check(z.string().min(1).max(MAX_PERSON).nullable(), query.get('person')),
    ),

  /** Filters kept under a name, for the whole Household. */
  'GET lenses': async (book) => ({ lenses: (await book()).ix.ledger.lenses }),

  /** `person` or `kind`, a group's title: only those Accounts, and what
   * they come to. */
  'GET accounts': async (book, query, { owners }, scope) =>
    accountsView(await book(), await listMoneyIn(scope), owners, {
      person: query.get('person') ?? undefined,
      kind: query.get('kind') ?? undefined,
    }),

  /** What the bank calls purchases, and the Category each name means. */
  'GET bank-categories': async (_book, _query, _household, scope) => ({
    categories: await listBankCategories(scope),
  }),

  /** `lens` is a Lens as JSON; `after` the last purchase the phone has. */
  'GET purchases': async (book, query) => {
    return purchasesView(await book(), {
      lens: lensIn(query),
      after: query.get('after') ?? undefined,
      limit: check(
        z.coerce.number().int().min(1).max(1000),
        query.get('limit') ?? 200,
      ),
    })
  },
}

// ─── Setting up, and what isn't the Ledger's ─────────────────────────────

interface OwnCaller {
  scope: HouseholdDatabase
  household: Household
  actor: HouseholdActor
  origin: string
  book: () => Promise<Book>
}
const idInput = z.object({ id: z.string().min(1).max(64) })

/** Answered fresh each time: the change number doesn't cover them. */
const OWN: Partial<
  Record<string, (caller: OwnCaller, sent: unknown) => Promise<unknown>>
> = {
  /** How each Account updates, and what it needs. */
  'GET updates': async ({ scope, book, origin }) =>
    updatesView(scope, await book(), origin),
  /** What a file would bring in. Nothing is saved. */
  'POST uploads/look': async ({ scope, book, actor }, sent) =>
    takeFile(scope, await book(), check(fileInput, sent), actor.email),
  'POST uploads/token': async ({ scope, book, actor, origin }, sent) => ({
    ...(await makeShortcut(scope, actor, check(tokenInput, sent))),
    updates: await updatesView(scope, await book(), origin),
  }),
  'POST uploads/revoke': async ({ scope, book, origin }, sent) => {
    await dropShortcut(scope, check(idInput, sent).id)
    return { updates: await updatesView(scope, await book(), origin) }
  },

  'GET agents': ({ scope, actor, origin }) =>
    agentsView(scope, actor.id, origin),
  'POST agents/create': async ({ scope, actor, origin }, sent) => ({
    ...(await makeAgent(scope, actor, check(agentInput, sent))),
    agents: await agentsView(scope, actor.id, origin),
  }),
  'POST agents/revoke': async ({ scope, actor, origin }, sent) => {
    await dropAgent(scope, actor.id, check(idInput, sent).id)
    return { agents: await agentsView(scope, actor.id, origin) }
  },

  'GET setup': async ({ scope, book, household, actor }) =>
    setupView(scope, await book(), household, actor),
  'POST setup/mark': async ({ scope, book, household, actor }, sent) => {
    await saveSetup(scope, check(setupMark, sent))
    return setupView(scope, await book(), household, actor)
  },
}

// ─── Who's in the Household ──────────────────────────────────────────────

/** The owner's alone; the functions themselves refuse anyone else. */
const MEMBERS: Partial<
  Record<
    string,
    (
      scope: HouseholdDatabase,
      actor: HouseholdActor,
      sent: unknown,
      origin: string,
    ) => Promise<{ link: string } | void>
  >
> = {
  /** The link is in this answer and nowhere else. */
  'POST household/invite': async (scope, actor, sent, origin) => {
    const { email } = check(z.object({ email: z.string().max(254) }), sent)
    const { token } = await createInvite(scope, actor, email)
    return { link: `${origin}/join/${token}` }
  },
  'POST household/uninvite': async (scope, actor, sent) => {
    const { id } = check(z.object({ id: z.uuid() }), sent)
    await revokeInvite(scope, actor, id)
  },
  'POST household/remove': async (scope, actor, sent) => {
    await removeMember(scope, actor, check(memberInput, sent).member)
  },
  'POST household/owner': async (scope, actor, sent) => {
    await transferOwnership(scope, actor, check(memberInput, sent).member)
  },
}
const memberInput = z.object({ member: z.string().min(1).max(128) })

// ─── Changes ─────────────────────────────────────────────────────────────

/** Which purchases to send back as they are now. */
type About =
  | { id: string }
  | { store: string; rules?: boolean }
  /** What Plan shows; `all` when purchases may have moved too. */
  | { plan: 'some' | 'all' }
  /** What Accounts shows, and the same. */
  | { accounts: 'some' | 'all' }
type Change = (
  scope: HouseholdDatabase,
  sent: unknown,
  by: string,
) => Promise<{ about: About; extra?: Record<string, unknown> }>

const ID = z.string().min(1).max(16)
const NAME = z.string().trim().min(1).max(60)
const STORE = z.string().min(1).max(80)

const moveInput = z.object({
  id: ID,
  category: NAME.nullable(),
  was: NAME.nullable(),
})
const noteInput = z.object({
  id: ID,
  note: z.string().trim().max(200).nullable(),
  was: z.string().nullable(),
})
/** Undoing a rule: the Moves it cleared, and where they were. */
const restoreInput = z.object({
  ids: z.array(ID).max(5000),
  category: NAME,
})
const alwaysInput = z.object({
  store: STORE,
  category: NAME.nullable(),
  was: NAME.nullable(),
  restore: restoreInput.optional(),
})

const ruleInput = z.object({
  store: STORE,
  /** The import Category it's only for; null for every purchase. */
  source: NAME.nullable(),
  /** Null removes the rule. */
  category: NAME.nullable(),
  /** Left out, a change keeps the rule's Tag and a removal takes it too. */
  tag: z.enum(['need', 'nice', 'fluff']).nullable().optional(),
  was: NAME.nullable(),
  /** As for "Always". */
  restore: restoreInput.optional(),
})
const pairInput = z.object({ goes: ID, stays: ID })
const dismissInput = z.object({ store: STORE, category: NAME })

const CENTS = z.number().int().min(0).max(100_000_000)
const targetInput = z.object({
  category: NAME,
  startsMonth: MONTH,
  /** Null removes the Target that starts that month. */
  amount: CENTS.nullable(),
  was: CENTS.nullable(),
})
const kindInput = z.object({
  tag: z.enum(['need', 'nice', 'fluff']),
  group: z.enum(['everyday', 'housing']),
})
const categoryInput = kindInput.extend({
  name: NAME,
  was: kindInput.nullable(),
})
const planInput = z.object({
  id: z.string().regex(/^pe_[a-z0-9]{6,24}$/),
  name: NAME,
  category: NAME,
  store: STORE.nullable(),
  amount: CENTS.min(1),
  cadence: z.enum(['once', 'monthly', 'quarterly', 'semiannual', 'annual']),
  anchor: z.iso.date(),
  active: z.boolean(),
})

const accountFields = accountInput.omit({ name: true }).extend({
  securedBy: NAME.nullable(),
  label: labelName.nullable(),
  displayName: NAME.nullable(),
})
const BALANCE = z
  .number()
  .int()
  .min(-MAX_BALANCE_CENTS)
  .max(MAX_BALANCE_CENTS)
  .nullable()
const balanceInput = z.object({
  date: z.iso.date(),
  /** Null: none that day. */
  amount: BALANCE,
  was: BALANCE,
})
const filingInput = z.object({
  use: z.enum(MONEY_IN_USES),
  category: NAME.nullable(),
  offset: CENTS.min(1).nullable(),
  note: z.string().trim().max(200).nullable(),
})

const keptLens = savedLensInput.omit({ id: true })
const setupInput = z.object({
  name: NAME,
  timeZone: z.string().min(1).max(64),
  people: z.array(z.string().max(MAX_PERSON)).max(MAX_PEOPLE),
})

const startInput = z.object({
  name: NAME,
  timeZone: z.string().min(1).max(64).optional(),
  people: z.array(z.string().max(MAX_PERSON)).max(MAX_PEOPLE).optional(),
})

const CHANGES: Partial<Record<string, Change>> = {
  /** A file's purchases, balances or both, as `uploads/look` showed them. */
  'POST uploads/save': async (scope, sent, by) => {
    const { purchases, balances, replaceBalances, ...file } = check(
      saveFileInput,
      sent,
    )
    const book = buildBook(await loadLedger(scope), today())
    const saved = await takeFile(scope, book, file, by, {
      purchases,
      balances,
      replaceBalances,
    })
    return { about: { accounts: 'all' }, extra: { saved } }
  },

  'POST purchases/move': async (scope, sent) => {
    const { id, category, was } = check(moveInput, sent)
    await moveTransaction(scope, id, category, was)
    return { about: { id } }
  },

  'POST purchases/note': async (scope, sent) => {
    const { id, note, was } = check(noteInput, sent)
    await noteTransaction(scope, id, note, was)
    return { about: { id } }
  },

  /** Everything from a Store goes to a Category: a store-wide Store Rule. */
  'POST stores/always': async (scope, sent) => {
    const { store, category, was, restore } = check(alwaysInput, sent)
    const undo = await saveStoreRule(
      scope,
      { sourceCategory: ANY_SOURCE, store, category },
      was,
    )
    if (restore) await restoreMoves(scope, restore.ids, restore.category)
    return { about: { store }, extra: { undo } }
  },

  /** Add, change or remove a Store Rule. A change keeps its Tag. */
  'POST rules/save': async (scope, sent) => {
    const { store, source, category, was, restore, ...rest } = check(
      ruleInput,
      sent,
    )
    const tag = rest.tag === undefined && category === null ? null : rest.tag
    const undo = await saveStoreRule(
      scope,
      {
        sourceCategory: source ?? ANY_SOURCE,
        store,
        category,
        tag,
      },
      was,
    )
    if (restore) await restoreMoves(scope, restore.ids, restore.category)
    return { about: { store, rules: true }, extra: { undo } }
  },

  /** Don't suggest this rule again, to anyone in the Household. */
  'POST rules/dismiss': async (scope, sent) => {
    const { store, category } = check(dismissInput, sent)
    await dismissSuggestion(scope, suggestionKey(store, category))
    return { about: { store, rules: true } }
  },

  /** A Category's Target from a month on, until a later one. */
  'POST targets/save': async (scope, sent) => {
    const { was, ...target } = check(targetInput, sent)
    await saveTarget(scope, target, was)
    return { about: { plan: 'some' } }
  },

  'POST categories/save': async (scope, sent) => {
    const { was, ...category } = check(categoryInput, sent)
    await saveCategoryKind(scope, category, was)
    return { about: { plan: 'some' } }
  },
  /** Everywhere it's named. */
  'POST categories/rename': async (scope, sent) => {
    const { from, to } = check(z.object({ from: NAME, to: NAME }), sent)
    await renameCategory(scope, from, to)
    return { about: { plan: 'all' } }
  },
  'POST categories/hide': async (scope, sent) => {
    const { name, hidden } = check(
      z.object({ name: NAME, hidden: z.boolean() }),
      sent,
    )
    await hideCategory(scope, name, hidden)
    return { about: { plan: 'some' } }
  },
  /** Only one nothing names. */
  'POST categories/delete': async (scope, sent) => {
    const { name } = check(z.object({ name: NAME }), sent)
    await deleteCategory(scope, name)
    return { about: { plan: 'some' } }
  },

  'POST bills/save': async (scope, sent) => {
    const { was, ...plan } = check(
      planInput.extend({ was: planInput.nullable() }),
      sent,
    )
    await savePlannedExpense(scope, plan, was)
    return { about: { plan: 'all' } }
  },
  'POST bills/delete': async (scope, sent) => {
    const { was } = check(z.object({ was: planInput }), sent)
    await removePlannedExpense(scope, was)
    return { about: { plan: 'all' } }
  },

  'POST pay/save': async (scope, sent) => {
    const { pay, was } = check(
      z.object({ pay: payInput, was: payInput.nullable() }),
      sent,
    )
    await savePaySchedule(scope, pay, was)
    return { about: { plan: 'some' } }
  },
  'POST pay/delete': async (scope, sent) => {
    const { was } = check(z.object({ was: payInput }), sent)
    await removePaySchedule(scope, was)
    return { about: { plan: 'some' } }
  },

  /** With `balance`, that day's too: a new one's first, a closed one's last. */
  'POST accounts/save': async (scope, sent, by) => {
    const { name, account, was, balance } = check(
      z.object({
        name: NAME,
        account: accountFields,
        was: accountFields.nullable(),
        balance: balanceInput.optional(),
      }),
      sent,
    )
    await saveAccountSeen(scope, name, account, was)
    if (balance)
      await saveBalanceSeen(
        scope,
        { account: name, ...balance },
        balance.was,
        by,
      )
    return {
      about: { accounts: was?.owner === account.owner ? 'some' : 'all' },
    }
  },
  /** Only one without purchases. */
  'POST accounts/delete': async (scope, sent) => {
    const { name, was } = check(z.object({ name: NAME, was: BALANCE }), sent)
    await removeAccount(scope, name, was)
    return { about: { accounts: 'some' } }
  },
  'POST balances/save': async (scope, sent, by) => {
    const { was, ...balance } = check(
      balanceInput.extend({ account: NAME }),
      sent,
    )
    await saveBalanceSeen(scope, balance, was, by)
    return { about: { accounts: 'some' } }
  },
  'POST labels/save': async (scope, sent) => {
    const { label, was, accounts } = check(
      z.object({
        label: labelInput,
        was: labelInput.nullable(),
        accounts: z
          .array(z.object({ name: NAME, displayName: NAME.nullable() }))
          .max(40)
          .default([]),
      }),
      sent,
    )
    await saveLabelSeen(scope, label, was, accounts)
    return { about: { accounts: 'some' } }
  },
  'POST labels/delete': async (scope, sent) => {
    const { name } = check(z.object({ name: labelName }), sent)
    await deleteLabel(scope, name)
    return { about: { accounts: 'some' } }
  },
  /** The day net worth is counted from; null for the one worked out. */
  'POST worth/start': async (scope, sent) => {
    const day = z.iso.date().nullable()
    const { date, was } = check(z.object({ date: day, was: day }), sent)
    const { baseline } = await loadLedger(scope)
    await saveBaselineSeen(scope, date, baseline, was)
    return { about: { accounts: 'some' } }
  },
  /** Its name, its day, and whom Accounts can be filed to. */
  'POST household/save': async (scope, sent) => {
    const { setup, was } = check(
      z.object({ setup: setupInput, was: setupInput }),
      sent,
    )
    await saveHouseholdSeen(scope, setup, was)
    return { about: { accounts: 'all' } }
  },
  /** Keep filters under a name, change them, or forget them (null). */
  'POST lenses/save': async (scope, sent, by) => {
    const { id, lens, was } = check(
      z.object({
        id: savedLensInput.shape.id,
        lens: keptLens.nullable(),
        was: keptLens.nullable(),
      }),
      sent,
    )
    await saveLensSeen(scope, id, lens, was, by)
    const { lenses } = await loadLedger(scope)
    return { about: { plan: 'some' }, extra: { lenses } }
  },
  /**
   * Two copies of a purchase become one. Asked again after a lost answer,
   * it's done already.
   */
  'POST duplicates/merge': async (scope, sent) => {
    const pair = check(pairInput, sent)
    const { txns } = await loadLedger(scope)
    const has = (id: string) => txns.some((t) => t.id === id)
    if (has(pair.goes) || !has(pair.stays)) await mergeDuplicate(scope, pair)
    return { about: { accounts: 'all' } }
  },
  /** They only look alike: stop asking. */
  'POST duplicates/keep': async (scope, sent) => {
    await keepBoth(scope, check(pairInput, sent))
    return { about: { accounts: 'some' } }
  },
  /** One Account's purchases from the first bulk import; `was` how many. */
  'POST accounts/remove-starting': async (scope, sent) => {
    const { name, was } = check(
      z.object({ name: NAME, was: z.number().int().min(1) }),
      sent,
    )
    const { txns } = await loadLedger(scope)
    const now = txns.filter((t) => t.starting && t.account === name).length
    if (now && now !== was)
      throw new ChangedError(
        'These purchases just changed. Nothing was removed.',
        now,
      )
    await removeStarting(scope, name)
    return { about: { accounts: 'all' } }
  },
  /** Say which Category a bank's own means, or null for none. */
  'POST bank-categories/file': async (scope, sent) => {
    const { name, category, was } = check(
      z.object({ name: NAME, category: NAME.nullable(), was: NAME.nullable() }),
      sent,
    )
    const key = bankKey(name)
    const now =
      (await listBankCategories(scope)).find((c) => bankKey(c.name) === key)
        ?.means ?? null
    if (now !== was && now !== category)
      throw new ChangedError(
        `Someone else just changed where ${name} goes. Yours wasn’t saved.`,
        now,
      )
    await fileBankCategory(scope, name, category)
    return {
      about: { plan: 'all' },
      extra: { bankCategories: await listBankCategories(scope) },
    }
  },
  /** An offset is a purchase of its own, so those may differ now. */
  'POST money-in/save': async (scope, sent, by) => {
    const { id, filing, was } = check(
      z.object({ id: ID, filing: filingInput, was: filingInput }),
      sent,
    )
    await fileMoneyInSeen(scope, id, filing, was, by)
    return { about: { accounts: 'all' } }
  },
}

/** What a change alters on screen: the totals, what's to sort, the rows. */
function after(book: Book, { owners }: Household, about: About) {
  const suggest = suggester(book.ix, book.today)
  const now = book.today.slice(0, 7)
  if ('plan' in about || 'accounts' in about)
    return {
      overviews: [overviewView(book, { month: now, owners })],
      sort: sortView(book),
      purchases: [],
      plan: planView(book),
      /** Purchases may read differently now: read them again. */
      reread: ('plan' in about ? about.plan : about.accounts) === 'all',
    }
  const store = 'store' in about ? about.store.toLowerCase() : null
  const rows = everyTxn(book.ix).filter((t) =>
    'id' in about ? t.id === about.id : t.store.toLowerCase() === store,
  )
  // This month's, and for one purchase the month it's in.
  const months = new Set(
    'id' in about ? [now, ...rows.map((t) => t.month)] : [now],
  )
  return {
    overviews: [...months].map((month) =>
      overviewView(book, { month, owners }),
    ),
    sort: sortView(book),
    purchases: rows.map((t) => purchaseRow(book, t, suggest)),
    ...('rules' in about && about.rules && { rules: rulesView(book) }),
  }
}

function check<T>(schema: z.ZodType<T>, value: unknown): T {
  const parsed = schema.safeParse(value)
  if (!parsed.success)
    throw new Refusal(400, 'bad_request', 'That can’t be read.')
  return parsed.data
}

/** A file is larger than anything else a phone sends. */
const LARGE = new Set(['POST uploads/look', 'POST uploads/save'])

async function body(request: Request, route = ''): Promise<unknown> {
  const type = request.headers.get('content-type')?.split(';')[0]?.trim()
  if (type?.toLowerCase() !== 'application/json')
    throw new Refusal(415, 'bad_request', 'Send application/json')
  try {
    return JSON.parse(
      await readLimited(
        request.body,
        LARGE.has(route) ? MAX_UPLOAD_BODY : MAX_BODY_BYTES,
      ),
    )
  } catch (error) {
    if (error instanceof BodyTooLarge)
      throw new Refusal(413, 'bad_request', 'That’s too large.')
    throw new Refusal(400, 'bad_request', 'That can’t be read.')
  }
}
