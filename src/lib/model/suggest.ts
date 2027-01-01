/**
 * Where a purchase most likely goes, best first, from what this Household has
 * already decided. In order of what they say:
 *  1. where Members Moved this Store's other purchases;
 *  2. where Stores that share a word of its name go ("Brightside Hardware"
 *     and "Elm Hardware");
 *  3. where purchases of about this size go, and what's used the most lately.
 * Never a guess from outside the Ledger. Pure.
 */
import { categoryOf, everyTxn } from './ledger'
import { pickableCategoryNames } from './categories'
import { UNCATEGORIZED } from './sorting'
import { addDays } from './dates'
import type { LedgerIndex } from './ledger'
import type { Txn } from './types'

/** Words that say nothing about what a Store sells. */
const PLAIN = new Set([
  'and',
  'the',
  'store',
  'shop',
  'company',
  'online',
  'payment',
  'purchase',
  'inc',
  'llc',
])
const RECENT_DAYS = 120

function wordsOf(store: string): Array<string> {
  return [
    ...new Set(
      store
        .toLowerCase()
        .split(/[^\p{L}\p{N}]+/u)
        .filter((w) => w.length > 2 && !/^\d+$/.test(w) && !PLAIN.has(w)),
    ),
  ]
}

export interface Suggester {
  /** Every Category that can be chosen, likeliest first. */
  (purchase: Pick<Txn, 'store' | 'amount'>): Array<string>
}

/** Reads the Ledger once; each purchase after that is quick. */
export function suggester(ix: LedgerIndex, today: string): Suggester {
  const names = pickableCategoryNames(ix).filter((n) => n !== UNCATEGORIZED)
  const pickable = new Set(names)
  const since = addDays(today, -RECENT_DAYS)
  const moves = new Map<string, Map<string, number>>()
  /** word → Category → the Stores with that word filed there. */
  const words = new Map<string, Map<string, Set<string>>>()
  const recent: Array<{ category: string; size: number }> = []
  for (const t of everyTxn(ix)) {
    const category = categoryOf(ix, t)
    if (!pickable.has(category)) continue
    const store = t.store.toLowerCase()
    if (t.category) {
      const m = moves.get(store) ?? new Map<string, number>()
      m.set(category, (m.get(category) ?? 0) + 1)
      moves.set(store, m)
    }
    for (const w of wordsOf(store)) {
      const by = words.get(w) ?? new Map<string, Set<string>>()
      by.set(category, (by.get(category) ?? new Set()).add(store))
      words.set(w, by)
    }
    if (t.date >= since) recent.push({ category, size: Math.abs(t.amount) })
  }
  const uses = new Map<string, number>()
  for (const r of recent) uses.set(r.category, (uses.get(r.category) ?? 0) + 1)

  return ({ store, amount }) => {
    const score = new Map<string, number>()
    const add = (category: string, by: number) =>
      score.set(category, (score.get(category) ?? 0) + by)
    const own = store.toLowerCase()
    for (const [category, n] of moves.get(own) ?? []) add(category, 100 + n)
    for (const w of wordsOf(store)) {
      const by = words.get(w)
      if (!by) continue
      const others = [...by].map(
        ([c, stores]) =>
          [c, [...stores].filter((s) => s !== own).length] as const,
      )
      const all = others.reduce((n, [, k]) => n + k, 0)
      for (const [c, k] of others) if (k) add(c, 10 * (k / all))
    }
    const size = Math.abs(amount)
    let near = 0
    const nearBy = new Map<string, number>()
    for (const r of recent)
      if (r.size >= size * 0.6 && r.size <= size * 1.6) {
        near++
        nearBy.set(r.category, (nearBy.get(r.category) ?? 0) + 1)
      }
    for (const [c, n] of nearBy) add(c, 2 * (n / near))
    for (const [c, n] of uses) add(c, n / recent.length)
    return [...names].sort(
      (a, b) => (score.get(b) ?? 0) - (score.get(a) ?? 0) || a.localeCompare(b),
    )
  }
}
