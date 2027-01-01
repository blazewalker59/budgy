/** Shared export adapter for the browser today and an Account-bound upload
 * token later. Authentication supplies the scope; CSV never chooses it. */
import { normalizeExport } from './exports'
import { finishReceipt, startReceipt } from './receipts'
import type { HouseholdDatabase } from '@/lib/households/scope'
import type { ExportFormat } from './exports'
import type { UpdateSource } from './receipts'
import { accountInputs } from '@/lib/db/schema'
import { householdRow } from '@/lib/households/scope'
import { findAccount, postTransactions } from '@/lib/ledger/accounts'
import { isDebt } from '@/lib/model/accounts'
import { recordMoneyIn } from '@/lib/moneyIn/service'
import { UserError } from '@/lib/errors'

export interface AccountExportInput {
  account: string
  text: string
  format: ExportFormat
  commit: boolean
  /** Take out the first import's purchases over its dates, for these. */
  replaceStarting?: boolean
}

export async function ingestAccountExport(
  db: HouseholdDatabase,
  data: AccountExportInput,
  updatedBy: string,
  source: UpdateSource = 'uploaded',
) {
  const account = await findAccount(db, data.account)
  if (account.closed) throw new UserError('Reopen this account to update it.')
  if (!['credit', 'checking', 'savings'].includes(account.kind))
    throw new UserError(
      'This account only tracks balances. Record one on its account sheet.',
    )
  if (data.format === 'apple-card' && account.kind !== 'credit')
    throw new UserError(
      'Apple Card exports only work with a credit card account.',
    )
  let normalized: ReturnType<typeof normalizeExport>
  try {
    normalized = normalizeExport(data.text, data.format, isDebt(account))
  } catch (error) {
    if (data.commit) {
      const id = crypto.randomUUID()
      await startReceipt(db, {
        id,
        account: account.name,
        source,
        updatedBy,
        dates: [],
      })
      await finishReceipt(db, id, null)
    }
    throw error
  }
  if (data.commit)
    await db
      .insert(accountInputs)
      .values(householdRow(db, { account: account.name, format: data.format }))
      .onConflictDoUpdate({
        target: [accountInputs.householdId, accountInputs.account],
        set: { format: data.format },
      })
  const summary = await postTransactions(db, {
    account: account.name,
    rows: normalized.rows,
    commit: data.commit,
    importedBy: updatedBy,
    via: source,
    excluded: normalized.excluded,
    replaceStarting: data.replaceStarting,
    coverage:
      normalized.fromDate && normalized.toDate
        ? { from: normalized.fromDate, to: normalized.toDate }
        : undefined,
  })
  // Only once the purchases are in; a retry adds none twice (docs/adr/0011).
  const moneyInAdded = data.commit
    ? await recordMoneyIn(db, account.name, normalized.incoming)
    : 0
  return {
    summary,
    /** Incoming rows in the export, kept as Money in. */
    incoming: normalized.incoming.length,
    moneyInAdded,
    excluded: normalized.excluded,
    fromDate: normalized.fromDate,
    toDate: normalized.toDate,
    total: normalized.total,
  }
}
