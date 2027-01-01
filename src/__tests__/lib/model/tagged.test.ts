import { describe, expect, it } from 'vitest'
import { ledger, txn } from '@test/factories'
import type { Tag, Txn } from '@/lib/model/types'
import { breakdown } from '@/lib/model/breakdown'
import { monthFlow } from '@/lib/model/flow'
import { ANY_SOURCE, indexLedger, tagOf } from '@/lib/model/ledger'
import { matchLens } from '@/lib/model/lens'
import { monthView } from '@/lib/model/month'
import { everydayRings } from '@/lib/model/rings'
import { TAGS } from '@/lib/model/types'

const MONTH = '2026-11'
const STORES = ['Toy Barn', 'Little Sprouts', 'Corner Pantry', 'Pup Spa']
const SOURCES = ['Kids', 'Groceries', 'Pets', 'Shopping', 'Drinks & dining']

/** The same made-up month for the same seed. */
function made(seed: number) {
  let x = seed * 7919 + 1
  const pick = <T>(list: ReadonlyArray<T>): T => {
    x = (x * 48271) % 2147483647
    return list[x % list.length]
  }
  return indexLedger(
    ledger({
      txns: Array.from({ length: 30 }, (_, i) =>
        txn({
          id: `t${i}`,
          date: `${MONTH}-05`,
          store: pick(STORES),
          sourceCategory: pick(SOURCES),
          // Moved on its own, it's its Category's Tag again.
          category: pick([null, null, null, 'Kids', 'Groceries']),
          amount: pick([1_200, 3_450, 8_000, 15_025]),
        }),
      ),
      rules: STORES.map((store) => ({
        store,
        sourceCategory: pick([ANY_SOURCE, ANY_SOURCE, 'Kids', 'Groceries']),
        category: pick([null, 'Kids', 'Shopping']),
        tag: pick<Tag | null>([null, ...TAGS]),
      })).filter((r) => r.category || r.tag),
    }),
  )
}

describe('a Store Rule’s Tag', () => {
  it('counts the same in the ring, Flow, the totals and the filter', () => {
    let split = 0
    for (let seed = 1; seed <= 200; seed++) {
      const ix = made(seed)
      const view = monthView(ix, MONTH, '2026-11-16', null, [])
      const rings = everydayRings(view, 9)
      const flow = monthFlow(view, null)
      const of = (tag: Tag) =>
        ix.ledger.txns
          .filter((t) => tagOf(ix, t) === tag)
          .reduce((n, t) => n + t.amount, 0)

      for (const tag of TAGS) {
        const match = (t: Txn) => matchLens(ix, t, { tags: [tag] }, new Set())
        const filtered = breakdown(ix, [MONTH], { match }, new Set())
        expect(filtered.totals.selected).toBe(of(tag))
        expect(rings.tags.find((t) => t.tag === tag)?.value ?? 0).toBe(of(tag))
        expect(flow.nodes.find((n) => n.id === tag)?.value ?? 0).toBe(of(tag))
      }
      expect(view.totals.flexibleSpent).toBe(of('nice') + of('fluff'))
      expect(rings.total).toBe(view.totals.spent)

      // Names and ids tell every part apart.
      const names = rings.slices.map((s) => s.name)
      expect(new Set(names).size).toBe(names.length)
      for (const f of [flow, monthFlow(view, null, { compact: true })]) {
        const ids = f.nodes.map((n) => n.id)
        expect(new Set(ids).size).toBe(ids.length)
      }
      // The Budget's own Categories stay whole.
      expect(new Set(view.everyday.map((c) => c.name)).size).toBe(
        view.everyday.length,
      )
      if (
        view.tagged.length > view.everyday.filter((c) => c.txns.length).length
      )
        split++
    }
    expect(split).toBeGreaterThan(50)
  })
})
