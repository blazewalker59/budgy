/**
 * The Ledger in the browser: one query holds every row, and each edit
 * patches it before the server answers (the server is the record; a failed
 * edit puts the old Ledger back, refetches, and says so). The other Member's
 * edits arrive on focus and every minute.
 */

import { useRef } from 'react'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import {
  addLabel,
  changeLabel,
  deleteAccount,
  deleteBalance,
  deleteLens,
  deletePay,
  deletePlan,
  dismissRuleSuggestion,
  getLedger,
  getSession,
  keepDuplicatePair,
  labelManyAccounts,
  mergeDuplicatePair,
  moveTxn,
  noteTxn,
  recordBalances,
  removeCategory,
  removeLabel,
  removeStartingPurchases,
  renameCategoryEverywhere,
  saveAccount,
  saveCategory,
  saveLens,
  savePay,
  savePlan,
  setCategoryHidden,
  setSetup,
  setStoreRule,
  setTarget,
  setTargets,
  setWorthBaseline,
} from './server'
import type { AccountEdit } from './server'
import type {
  AccountLabel,
  Balance,
  Category,
  Ledger,
  PaySchedule,
  Plan,
  SavedLens,
  StoreRule,
  Tag,
} from '@/lib/model/types'
import type { SetupChange } from '@/lib/ledger/setup'
import { newCategory } from '@/lib/model/defaults'
import { clientMessage } from '@/lib/errors'
import { ANY_SOURCE, TRANSFER } from '@/lib/model/ledger'
import { filedFirst, pairKey } from '@/lib/model/duplicates'
import { suggestionKey } from '@/lib/model/rules'
import { renamedLedger } from '@/lib/model/categories'
import { markStep } from '@/lib/model/setup'
import {
  labeledLedger,
  relabeledLedger,
  unlabeledLedger,
} from '@/lib/model/labels'

export const SESSION_KEY = ['session'] as const
export const LEDGER_KEY = ['ledger'] as const

/** Shown once for every failed Ledger save (LedgerSaveError). */
let saveError: string | null = null
const saveErrorListeners = new Set<() => void>()

function publishSaveError(next: string | null) {
  saveError = next
  for (const listener of saveErrorListeners) listener()
}

export function reportSaveError(error: unknown) {
  publishSaveError(clientMessage(error, 'Couldn’t save. Try again.'))
}

export function clearSaveError() {
  if (saveError) publishSaveError(null)
}

export function subscribeSaveError(listener: () => void) {
  saveErrorListeners.add(listener)
  return () => saveErrorListeners.delete(listener)
}

export function currentSaveError() {
  return saveError
}

/** Never reuse another login's or Household's cached Ledger. */
function useLedgerKey() {
  const { data: session } = useSession()
  return [
    ...LEDGER_KEY,
    session?.status === 'member' ? session.member.id : null,
    session?.status === 'member' ? session.household.id : null,
  ] as const
}

export function useSession() {
  return useQuery({
    queryKey: SESSION_KEY,
    queryFn: () => getSession(),
    staleTime: 15_000,
    refetchInterval: 60_000,
    refetchOnWindowFocus: true,
  })
}

export function useLedgerQuery(enabled: boolean) {
  const queryKey = useLedgerKey()
  return useQuery({
    queryKey,
    queryFn: () => getLedger(),
    enabled,
    staleTime: 15_000,
    refetchInterval: 60_000,
    refetchOnWindowFocus: true,
  })
}

/** Name a Category in an edit and it exists from then on. */
function withCategory(l: Ledger, name: string | null | undefined): Ledger {
  if (!name || name === TRANSFER || l.categories.some((c) => c.name === name))
    return l
  return { ...l, categories: [...l.categories, newCategory(name)] }
}

/**
 * `send` also gets the Ledger as it was when the Member made the edit, to say
 * what they saw: the server doesn't save over someone else's newer change.
 * Edits that say so take turns, so your own second one isn't taken for that.
 */
function useEdit<TVars extends object>(
  send: (vars: TVars, saw: Ledger | undefined) => Promise<unknown>,
  patch: (ledger: Ledger, vars: TVars) => Ledger,
  { inTurn = false } = {},
) {
  const queryClient = useQueryClient()
  const queryKey = useLedgerKey()
  const saw = useRef(new WeakMap<object, Ledger>())
  return useMutation({
    ...(inTurn ? { scope: { id: 'ledger-edits' } } : {}),
    mutationFn: (vars: TVars) => send(vars, saw.current.get(vars)),
    onMutate: async (vars: TVars) => {
      await queryClient.cancelQueries({ queryKey })
      const previous = queryClient.getQueryData<Ledger>(queryKey)
      if (previous) {
        saw.current.set(vars, previous)
        queryClient.setQueryData<Ledger>(queryKey, patch(previous, vars))
      }
      return { previous, queryKey }
    },
    onError: (error, _vars, context) => {
      const key = context?.queryKey ?? queryKey
      if (context?.previous) queryClient.setQueryData(key, context.previous)
      reportSaveError(error)
      // The copy we rolled back to can be stale. Replace it with the server's
      // Ledger when that read works; a failed read keeps the rollback and the
      // alert, instead of taking down the screen.
      void getLedger()
        .then((ledger) => {
          queryClient.setQueryData(key, ledger)
        })
        .catch(() => {
          // The alert already explains the failed save.
        })
    },
    onSuccess: () => clearSaveError(),
  })
}

export function useMoveTxn() {
  return useEdit(
    (v: { id: string; category: string | null }, saw) =>
      moveTxn({
        data: { ...v, was: saw?.txns.find((t) => t.id === v.id)?.category },
      }),
    (l, v) =>
      withCategory(
        {
          ...l,
          txns: l.txns.map((t) =>
            t.id === v.id ? { ...t, category: v.category } : t,
          ),
        },
        v.category,
      ),
    { inTurn: true },
  )
}

export function useNoteTxn() {
  return useEdit(
    (v: { id: string; note: string | null }, saw) =>
      noteTxn({
        data: { ...v, was: saw?.txns.find((t) => t.id === v.id)?.note },
      }),
    (l, v) => ({
      ...l,
      txns: l.txns.map((t) =>
        t.id === v.id ? { ...t, note: v.note?.trim() || null } : t,
      ),
    }),
    { inTurn: true },
  )
}

type RulePatch = {
  sourceCategory: string
  store: string
  category?: string | null
  tag?: Tag | null
}

export function useSetStoreRule() {
  return useEdit(
    (v: RulePatch) => setStoreRule({ data: v }),
    (l, v) => {
      const same = (r: StoreRule) =>
        r.sourceCategory === v.sourceCategory && r.store === v.store
      const current = l.rules.find(same)
      const next: StoreRule = {
        sourceCategory: v.sourceCategory,
        store: v.store,
        category:
          v.category === undefined ? (current?.category ?? null) : v.category,
        tag: v.tag === undefined ? (current?.tag ?? null) : v.tag,
      }
      if (next.category === v.sourceCategory) next.category = null
      const rest = l.rules.filter((r) => !same(r))
      // A store-wide rule clears Moves of the Store to the same place.
      const redundant = (t: Ledger['txns'][number]) =>
        v.sourceCategory === ANY_SOURCE &&
        next.category !== null &&
        t.category === next.category &&
        t.store.toLowerCase() === v.store.toLowerCase() &&
        // Unless a rule for its own import Category would take it back.
        !l.rules.some(
          (r) =>
            r.sourceCategory === t.sourceCategory &&
            r.store.toLowerCase() === t.store.toLowerCase(),
        )
      return withCategory(
        {
          ...l,
          rules: next.category || next.tag ? [...rest, next] : rest,
          txns: l.txns.some(redundant)
            ? l.txns.map((t) => (redundant(t) ? { ...t, category: null } : t))
            : l.txns,
        },
        next.category,
      )
    },
  )
}

export function useSetTarget() {
  return useEdit(
    (
      v: { category: string; startsMonth: string; amount: number | null },
      saw,
    ) =>
      setTarget({
        data: {
          ...v,
          was:
            saw &&
            (saw.targets.find(
              (t) =>
                t.category === v.category && t.startsMonth === v.startsMonth,
            )?.amount ??
              null),
        },
      }),
    (l, v) => {
      const rest = l.targets.filter(
        (t) => !(t.category === v.category && t.startsMonth === v.startsMonth),
      )
      return v.amount === null
        ? { ...l, targets: rest }
        : withCategory(
            {
              ...l,
              targets: [
                ...rest,
                {
                  category: v.category,
                  startsMonth: v.startsMonth,
                  amount: v.amount,
                },
              ],
            },
            v.category,
          )
    },
    { inTurn: true },
  )
}

/** Skip a setup step, mark one done, or put the checklist away. */
export function useSetup() {
  return useEdit(
    (v: SetupChange) => setSetup({ data: v }),
    (l, v) => ({
      ...l,
      setup:
        'step' in v
          ? markStep(l.setup, v.step, v.mark)
          : { ...l.setup, dismissed: v.dismissed },
    }),
  )
}

/** Many Targets from one month on (setup's "accept all"). */
export function useSetTargets() {
  return useEdit(
    (v: {
      startsMonth: string
      targets: Array<{ category: string; amount: number }>
    }) => setTargets({ data: v }),
    (l, v) => {
      const names = new Set(v.targets.map((t) => t.category))
      let next: Ledger = {
        ...l,
        targets: [
          ...l.targets.filter(
            (t) => !(names.has(t.category) && t.startsMonth === v.startsMonth),
          ),
          ...v.targets.map((t) => ({ ...t, startsMonth: v.startsMonth })),
        ],
      }
      for (const name of names) next = withCategory(next, name)
      return next
    },
  )
}

export function useSaveCategory() {
  return useEdit(
    (v: Category) => saveCategory({ data: v }),
    (l, v) => {
      const had = l.categories.find((c) => c.name === v.name)
      const next: Category = { ...v }
      if (had?.hidden) next.hidden = true
      return {
        ...l,
        categories: [...l.categories.filter((c) => c.name !== v.name), next],
      }
    },
  )
}

/** Rename a Category everywhere (src/lib/ledger/categories.ts). */
export function useRenameCategory() {
  return useEdit(
    (v: { from: string; to: string }) => renameCategoryEverywhere({ data: v }),
    (l, v) => renamedLedger(l, v.from, v.to.trim()),
  )
}

export function useHideCategory() {
  return useEdit(
    (v: { name: string; hidden: boolean }) => setCategoryHidden({ data: v }),
    (l, v) => ({
      ...l,
      categories: l.categories.map((c) => {
        if (c.name !== v.name) return c
        const { hidden: _h, ...rest } = c
        return v.hidden ? { ...rest, hidden: true } : rest
      }),
    }),
  )
}

export function useDeleteCategory() {
  return useEdit(
    (v: { name: string }) => removeCategory({ data: v }),
    (l, v) => ({
      ...l,
      categories: l.categories.filter((c) => c.name !== v.name),
    }),
  )
}

export function useSaveAccount() {
  return useEdit(
    (v: AccountEdit) => saveAccount({ data: v }),
    (l, { isNew: _new, ...v }) => ({
      ...l,
      accounts: l.accounts.some((a) => a.name === v.name)
        ? l.accounts.map((a) => (a.name === v.name ? { ...a, ...v } : a))
        : [...l.accounts, { ...v, sourceName: v.name }],
    }),
  )
}

/** Add an Account label. */
export function useAddLabel() {
  return useEdit(
    (v: AccountLabel) => addLabel({ data: v }),
    (l, v) => ({
      ...l,
      labels: [...l.labels, { ...v, name: v.name.trim() }].sort((a, b) =>
        a.name.localeCompare(b.name),
      ),
    }),
  )
}

/** Rename or recolour an Account label; its Accounts follow a rename. */
export function useChangeLabel() {
  return useEdit(
    (v: AccountLabel & { from: string }) => changeLabel({ data: v }),
    (l, { from, ...next }) =>
      relabeledLedger(l, from, { ...next, name: next.name.trim() }),
  )
}

export function useDeleteLabel() {
  return useEdit(
    (v: { name: string }) => removeLabel({ data: v }),
    (l, v) => unlabeledLedger(l, v.name),
  )
}

/** Give several Accounts one label, each with its "Shown as". */
export function useLabelAccounts() {
  return useEdit(
    (v: {
      label: string
      accounts: Array<{ name: string; displayName: string | null }>
    }) => labelManyAccounts({ data: v }),
    (l, v) => labeledLedger(l, v.label, v.accounts),
  )
}

export function useDeleteAccount() {
  return useEdit(
    (v: { name: string }) => deleteAccount({ data: v }),
    (l, v) => ({
      ...l,
      accounts: l.accounts.filter((a) => a.name !== v.name),
      balances: l.balances.filter((b) => b.account !== v.name),
    }),
  )
}

/**
 * Record Balances (one, or a whole history); same day replaces. With
 * `replace` (an Account), its earlier Balances go first.
 */
export function useRecordBalances() {
  return useEdit(
    (v: { balances: Array<Balance>; replace?: string }) =>
      recordBalances({ data: v }),
    (l, v) => {
      const key = (b: Balance) => `${b.account}|${b.date}`
      const fresh = new Set(v.balances.map(key))
      return {
        ...l,
        balances: [
          ...l.balances.filter(
            (b) => b.account !== v.replace && !fresh.has(key(b)),
          ),
          ...v.balances,
        ].sort((a, b) => (a.date < b.date ? -1 : 1)),
      }
    },
  )
}

/** Take out the starting purchases still here (one Account's, or all). */
export function useRemoveStarting() {
  return useEdit(
    (v: { account?: string }) => removeStartingPurchases({ data: v }),
    (l, v) => ({
      ...l,
      txns: l.txns.filter(
        (t) =>
          !t.starting || (v.account !== undefined && t.account !== v.account),
      ),
    }),
  )
}

/** The two become one (src/lib/ledger/duplicates.ts, `mergeDuplicate`). */
export function useMergeDuplicate() {
  return useEdit(
    (v: { goes: string; stays: string }) => mergeDuplicatePair({ data: v }),
    (l, v) => {
      const goes = l.txns.find((t) => t.id === v.goes)
      if (!goes) return l
      return {
        ...l,
        txns: l.txns
          .filter((t) => t.id !== v.goes)
          .map((t) => {
            if (t.id !== v.stays) return t
            const [filed, other] = filedFirst(t, goes) ? [t, goes] : [goes, t]
            return {
              ...t,
              store: filed.store,
              sourceCategory: filed.sourceCategory,
              category: filed.category ?? other.category ?? null,
              note: filed.note ?? other.note ?? null,
              ...(t.synced || goes.synced ? { synced: true } : {}),
            }
          }),
      }
    },
  )
}

export function useKeepDuplicate() {
  return useEdit(
    (v: { goes: string; stays: string }) => keepDuplicatePair({ data: v }),
    (l, v) => ({ ...l, kept: [...l.kept, pairKey(v.goes, v.stays)] }),
  )
}

export function useDismissRuleSuggestion() {
  return useEdit(
    (v: { store: string; category: string }) =>
      dismissRuleSuggestion({ data: v }),
    (l, v) => ({
      ...l,
      dismissed: [...l.dismissed, suggestionKey(v.store, v.category)],
    }),
  )
}

export function useWorthBaseline() {
  return useEdit(
    (v: { date: string | null }) => setWorthBaseline({ data: v }),
    (l, v) => ({ ...l, baseline: v.date }),
  )
}

export function useDeleteBalance() {
  return useEdit(
    (v: { account: string; date: string }) => deleteBalance({ data: v }),
    (l, v) => ({
      ...l,
      balances: l.balances.filter(
        (b) => b.account !== v.account || b.date !== v.date,
      ),
    }),
  )
}

export function useSavePlan() {
  return useEdit(
    (v: Plan, saw) =>
      savePlan({
        data: {
          ...v,
          was: saw && (saw.plans.find((p) => p.id === v.id) ?? null),
        },
      }),
    (l, v) =>
      withCategory(
        {
          ...l,
          plans: l.plans.some((p) => p.id === v.id)
            ? l.plans.map((p) => (p.id === v.id ? v : p))
            : [...l.plans, v],
        },
        v.category,
      ),
    { inTurn: true },
  )
}

export function useDeletePlan() {
  return useEdit(
    (v: { id: string }) => deletePlan({ data: v }),
    (l, v) => ({ ...l, plans: l.plans.filter((p) => p.id !== v.id) }),
  )
}

export function newPlanId(): string {
  return `pe_${crypto.randomUUID().replace(/-/g, '').slice(0, 12)}`
}

export function useSavePay() {
  return useEdit(
    (v: PaySchedule) => savePay({ data: v }),
    (l, v) => ({
      ...l,
      pay: l.pay.some((p) => p.id === v.id)
        ? l.pay.map((p) => (p.id === v.id ? v : p))
        : [...l.pay, v],
    }),
  )
}

export function useDeletePay() {
  return useEdit(
    (v: { id: string }) => deletePay({ data: v }),
    (l, v) => ({ ...l, pay: l.pay.filter((p) => p.id !== v.id) }),
  )
}

export function newPayId(): string {
  return `ps_${crypto.randomUUID().replace(/-/g, '').slice(0, 12)}`
}

export function useSaveLens() {
  return useEdit(
    (v: SavedLens) => saveLens({ data: v }),
    (l, v) => ({
      ...l,
      lenses: [...l.lenses.filter((x) => x.id !== v.id), v].sort((a, b) =>
        a.name.localeCompare(b.name),
      ),
    }),
  )
}

export function useDeleteLens() {
  return useEdit(
    (v: { id: string }) => deleteLens({ data: v }),
    (l, v) => ({ ...l, lenses: l.lenses.filter((x) => x.id !== v.id) }),
  )
}

export function newLensId(): string {
  return `ln_${crypto.randomUUID().replace(/-/g, '').slice(0, 12)}`
}
