/**
 * How each Account updates, on the iPhone (docs/adr/0017): what the web's
 * Updates tab says (src/components/accounts/AccountUpdates.tsx), one file
 * taken as an export or a balance history, and the Shortcut's tokens.
 * Everything is saved by the same functions as the web's.
 */
import { z } from 'zod'
import type { Book } from '@/lib/model/book'
import type { Account } from '@/lib/model/types'
import type { HouseholdDatabase } from '@/lib/households/scope'
import type { ExportFormat } from '@/lib/updates/exports'
import type { HistoryRow, TransactionHistory } from '@/lib/import/history'
import { UserError } from '@/lib/errors'
import {
  guessDirection,
  parseBalanceHistory,
  purchasesFrom,
  rebuildBalances,
} from '@/lib/import/history'
import {
  clearBalances,
  postTransactions,
  recordBalances,
} from '@/lib/ledger/accounts'
import { MAX_BALANCE_CENTS, isDebt } from '@/lib/model/accounts'
import { checkedAgo } from '@/lib/model/bankHealth'
import { dayLabel } from '@/lib/model/dates'
import { everyTxn } from '@/lib/model/ledger'
import { dollars } from '@/lib/model/money'
import { listConnections } from '@/lib/updates/connections'
import {
  EXPORT_FORMATS,
  EXPORT_TOO_LARGE,
  MAX_EXPORT_BYTES,
  UPLOAD_PATH,
  detectExport,
  withinExportLimit,
} from '@/lib/updates/exports'
import { ingestAccountExport } from '@/lib/updates/ingest'
import { listAccountUpdates } from '@/lib/updates/queries'
import {
  createUploadToken,
  listUploadTokens,
  revokeUploadToken,
} from '@/lib/updates/uploads'

/** An export at its largest, with room for how JSON writes it. */
export const MAX_UPLOAD_BODY = 2 * MAX_EXPORT_BYTES + 64 * 1024
/** More than this at once isn't one Account's history. */
const MAX_BALANCES = 5000
/** Purchases and balances shown before they're saved. */
const SHOWN = 8

const spends = (a: Account) =>
  ['credit', 'checking', 'savings'].includes(a.kind)
const seconds = (at: Date | string | number | null | undefined) =>
  at ? Math.floor(new Date(at).getTime() / 1000) : null

type Update = Awaited<ReturnType<typeof listAccountUpdates>>[number]
type Connection = Awaited<ReturnType<typeof listConnections>>[number]
type Token = Awaited<ReturnType<typeof listUploadTokens>>[number]
/** What an Account asks for, if anything. */
type Ask = 'bridge' | 'retry' | 'link' | 'setup' | 'balance'

function status(
  account: Account,
  update: Update | undefined,
  connections: Array<Connection>,
  tokens: Array<Token>,
  last: { amount: number; date: string } | undefined,
) {
  const spending = spends(account)
  const banks = connections.flatMap((c) => c.accounts)
  const bank = banks.find((b) => b.account === account.name)
  const from = connections.find((c) => c.id === bank?.connectionId)
  const paused =
    from && (from.status === 'payment_required' || from.status === 'revoked')
      ? (from.lastError ?? 'Bridge stopped sharing it.')
      : null
  const way = bank ? 'bank' : tokens.length ? 'shortcut' : 'hand'
  const latest = update?.latest
  const done = update?.success?.finishedAt
  const worst = (): {
    tone: 'over' | 'nice' | 'muted'
    line: string
    says: string | null
    ask: Ask | null
  } => {
    if (bank && paused)
      return {
        tone: 'over',
        line: 'Bank sync paused',
        says: paused,
        ask: 'bridge',
      }
    if (bank?.problem || bank?.problemKind === 'reauth')
      return bank.problemKind === 'reauth'
        ? {
            tone: 'nice',
            line: `Sign in to ${bank.institution} in Bridge`,
            says: bank.problem,
            ask: 'bridge',
          }
        : {
            tone: 'nice',
            line: 'Couldn’t sync this time',
            says: bank.problem,
            ask: 'retry',
          }
    if (bank && !bank.present)
      return {
        tone: 'over',
        line: 'The bank stopped sharing it',
        says: `SimpleFIN stopped sharing ${bank.name}. Check Bridge, or link another account.`,
        ask: 'link',
      }
    if (latest?.status === 'failed')
      return {
        tone: 'over',
        line: 'Last update failed',
        says: latest.message,
        ask: way === 'hand' ? 'setup' : null,
      }
    if (latest?.status === 'attention')
      return {
        tone: 'nice',
        line: 'Purchases to review',
        says: latest.message,
        ask: null,
      }
    if (spending && way === 'hand')
      return {
        tone: 'nice',
        line: done
          ? `Uploaded by hand · ${checkedAgo(done)}`
          : 'Not set up yet',
        says: null,
        ask: 'setup',
      }
    const via = bank
      ? `Bank sync · ${bank.syncedThrough ? `through ${dayLabel(bank.syncedThrough)}` : 'first sync soon'}`
      : way === 'shortcut'
        ? `Shortcut · ${done ? checkedAgo(done) : 'not used yet'}`
        : null
    const balance = last
      ? `${dollars(last.amount)} on ${dayLabel(last.date)}`
      : 'No balance yet'
    return {
      tone: 'muted',
      line: via ?? balance,
      says: null,
      ask: via ? null : 'balance',
    }
  }
  const now = worst()
  return {
    name: account.name,
    ...now,
    /** Something's wrong, or there's a better way: not just quiet. */
    needs: now.tone !== 'muted',
    way,
    /** Takes purchases, not only balances. */
    spending,
    bank: bank
      ? {
          connection: bank.connectionId,
          id: bank.providerId,
          name: bank.name,
          bank: bank.institution,
          through: bank.syncedThrough,
          /** Older purchases are still coming in. */
          filling: spending && !bank.historyComplete,
        }
      : null,
    /** In seconds. */
    updated: seconds(done),
    last:
      latest?.status === 'succeeded'
        ? {
            added: latest.added,
            updated: latest.updated,
            matched: latest.linked,
            skipped: latest.skipped,
            from: latest.fromDate,
            to: latest.toDate,
          }
        : null,
    issues: (latest?.issues ?? []).slice(0, 5).map((i) => ({
      date: i.date,
      what: i.description,
      amount: Math.round(i.amount * 100),
      why: i.reason,
    })),
    format: update?.format ?? null,
    shortcuts: tokens.map((t) => ({
      id: t.id,
      starts: t.prefix,
      by: t.memberEmail,
      format: t.format,
      made: seconds(t.createdAt),
      used: seconds(t.lastUsedAt),
    })),
  }
}

const RANK = { over: 0, nice: 1, muted: 2 } as const

export async function updatesView(
  scope: HouseholdDatabase,
  book: Book,
  origin: string,
) {
  const [updates, connections, tokens] = await Promise.all([
    listAccountUpdates(scope),
    listConnections(scope),
    listUploadTokens(scope),
  ])
  const { accounts, balances } = book.ix.ledger
  return {
    /** Where a Shortcut sends its file. */
    url: `${origin}${UPLOAD_PATH}`,
    /** What needs someone first, the worst first. */
    accounts: accounts
      .filter((a) => !a.closed)
      .map((a) =>
        status(
          a,
          updates.find((u) => u.account === a.name),
          connections,
          tokens.filter((t) => t.account === a.name),
          balances.filter((b) => b.account === a.name).at(-1),
        ),
      )
      .sort(
        (a, b) =>
          RANK[a.tone] - RANK[b.tone] ||
          (a.needs ? a.line.localeCompare(b.line) : 0) ||
          a.name.localeCompare(b.name),
      ),
  }
}
export type UpdatesView = Awaited<ReturnType<typeof updatesView>>

// ─── One file ────────────────────────────────────────────────────────────

const NAME = z.string().trim().min(1).max(60)
const FORMAT = z.enum(EXPORT_FORMATS)
export const fileInput = z.object({
  account: NAME,
  text: z.string().min(1),
  /** How its amounts read; left out, it's worked out. */
  format: FORMAT.optional(),
  /** A balance the person knows, to work the others back from. */
  known: z
    .object({
      date: z.iso.date(),
      amount: z.number().int().min(-MAX_BALANCE_CENTS).max(MAX_BALANCE_CENTS),
    })
    .nullable()
    .default(null),
  /** Take out the first import's purchases over the same dates. */
  replaceStarting: z.boolean().default(false),
})
export const saveFileInput = fileInput.extend({
  purchases: z.boolean(),
  balances: z.boolean(),
  /** Forget the Account's other balances. */
  replaceBalances: z.boolean().default(false),
})
interface Saving {
  purchases: boolean
  balances: boolean
  replaceBalances: boolean
}

/**
 * A file as this Account takes it: its purchases, its balances, or both, as
 * the web's two uploads would. Without `save`, only what would happen.
 */
export async function takeFile(
  scope: HouseholdDatabase,
  book: Book,
  input: z.infer<typeof fileInput>,
  by: string,
  save: Saving | null = null,
) {
  const { ledger } = book.ix
  const account = ledger.accounts.find((a) => a.name === input.account)
  if (!account) throw new UserError(`No account named "${input.account}".`)
  if (account.closed) throw new UserError('Reopen this account to update it.')
  if (!withinExportLimit(input.text)) throw new UserError(EXPORT_TOO_LARGE)
  const text = input.text.replace(/^\uFEFF/, '')
  const parsed = parseBalanceHistory(text)
  const moves = parsed.kind === 'transactions' ? parsed : parsed.changes
  const debt = isDebt(account)
  const buys = spends(account) && !!moves?.changes.length
  if (!moves?.changes.length && !('rows' in parsed && parsed.rows.length))
    throw new UserError(
      'There are no dates and amounts in that file. Choose a CSV of purchases or of balances.',
    )

  const format =
    input.format ??
    detectExport(text) ??
    (await listAccountUpdates(scope)).find((u) => u.account === account.name)
      ?.format ??
    (moves ? guessFormat(moves, debt) : null)
  const rows: Array<HistoryRow> =
    parsed.kind === 'balances'
      ? parsed.rows
      : input.known
        ? rebuildBalances(
            parsed.changes,
            direction(parsed, debt, format),
            input.known,
          )
        : []
  if (rows.length > MAX_BALANCES)
    throw new UserError('That’s too many balances at once. Split the file.')

  const purchases =
    buys && moves && (!save || save.purchases)
      ? await takePurchases(scope, {
          account,
          text,
          moves,
          format: format!,
          by,
          save: !!save,
          replaceStarting: input.replaceStarting,
        })
      : null
  if (save?.balances && rows.length) {
    if (save.replaceBalances) await clearBalances(scope, account.name)
    await recordBalances(
      scope,
      rows.map((r) => ({ account: account.name, ...r })),
      by,
    )
  }
  const over = ({ from, to }: { from: string | null; to: string | null }) =>
    from && to
      ? everyTxn(book.ix).filter(
          (t) =>
            t.starting &&
            t.account === account.name &&
            t.date >= from &&
            t.date <= to,
        ).length
      : 0
  const point = (r: HistoryRow) => ({ date: r.date, amount: r.amount })
  return {
    purchases: purchases && {
      ...purchases,
      /** The first import's over the same dates, which these can replace. */
      starting: over(purchases),
    },
    balances: rows.length
      ? {
          count: rows.length,
          first: point(rows[0]!),
          last: point(rows.at(-1)!),
          /** The newest first, to check against a statement. */
          some: rows.slice(-SHOWN).reverse().map(point),
          /** Worked back from the one the person knew. */
          worked: parsed.kind === 'transactions',
          /** Lines with no date and balance. */
          skipped: parsed.kind === 'balances' ? parsed.skipped : 0,
          here: ledger.balances.filter((b) => b.account === account.name)
            .length,
        }
      : null,
    /** Balances can be worked out from one the person knows. */
    asksBalance: parsed.kind === 'transactions',
    format,
    formats: EXPORT_FORMATS.filter(
      (f) => f !== 'apple-card' || account.kind === 'credit',
    ),
  }
}
export type FileView = Awaited<ReturnType<typeof takeFile>>

/** Which way its amounts run, when nothing says: as most rows would. */
function guessFormat(moves: TransactionHistory, debt: boolean): ExportFormat {
  if (moves.split) return 'debit-credit'
  return (guessDirection(moves, debt) === 1) === debt
    ? 'spending-positive'
    : 'money-out-negative'
}

/** How its amounts move the balance, as the format says. */
function direction(
  moves: TransactionHistory,
  debt: boolean,
  format: ExportFormat | null,
): 1 | -1 {
  if (moves.split || !format || format === 'debit-credit')
    return guessDirection(moves, debt)
  return (format !== 'money-out-negative') === debt ? 1 : -1
}

async function takePurchases(
  scope: HouseholdDatabase,
  it: {
    account: Account
    text: string
    moves: TransactionHistory
    format: ExportFormat
    by: string
    save: boolean
    replaceStarting: boolean
  },
) {
  const { account, moves, replaceStarting } = it
  const debt = isDebt(account)
  const named = (commit: boolean) =>
    ingestAccountExport(
      scope,
      {
        account: account.name,
        text: it.text,
        format: it.format,
        commit,
        replaceStarting,
      },
      it.by,
    )
  // A bank's own names for its columns: read the looser way, but only when
  // every line of it can be.
  const loose = async (commit: boolean) => {
    const found = purchasesFrom(moves, direction(moves, debt, it.format), debt)
    const excluded = found.moving + found.moneyIn + found.unnamed
    const days = moves.changes.map((c) => c.date)
    const [fromDate, toDate] = [days[0]!, days.at(-1)!]
    const summary = await postTransactions(scope, {
      account: account.name,
      rows: found.rows,
      commit,
      importedBy: it.by,
      via: 'uploaded',
      replaceStarting,
      excluded,
      coverage: { from: fromDate, to: toDate },
    })
    return { summary, fromDate, toDate, incoming: 0, excluded }
  }
  let read: typeof named | typeof loose = named
  let found: Awaited<ReturnType<typeof named | typeof loose>>
  try {
    found = await named(false)
  } catch (error) {
    if (!(error instanceof UserError) || moves.skipped) throw error
    if (!purchasesFrom(moves, 1, debt).rows.length && !moves.split) throw error
    if (moves.changes.every((c) => !c.description)) throw error
    read = loose
    found = await loose(false)
  }
  if (it.save) found = await read(true)
  const { summary } = found
  return {
    from: found.fromDate,
    to: found.toDate,
    added: summary.added,
    here: summary.alreadyHad + summary.duplicates.length,
    /** Payments, transfers and the like. */
    left: summary.notSpending,
    moneyIn: found.incoming,
    replaced: summary.replaced,
    /** Categories and notes that carry over from the ones replaced. */
    carried: summary.carried,
    uncategorized: summary.filed.filter((f) => f.how === 'uncategorized')
      .length,
    some: summary.filed.slice(0, SHOWN).map((f) => ({
      date: f.date,
      what: f.description,
      category: f.category,
      amount: Math.round(f.amount * 100),
    })),
  }
}

// ─── Shortcut ────────────────────────────────────────────────────────────

export const tokenInput = z.object({ account: NAME, format: FORMAT })

/** The token is in this answer and nowhere else. */
export async function makeShortcut(
  scope: HouseholdDatabase,
  member: { id: string; email: string },
  { account, format }: z.infer<typeof tokenInput>,
) {
  const { token } = await createUploadToken(scope, member, account, format)
  return { token }
}
export const dropShortcut = revokeUploadToken
