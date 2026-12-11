import { describe, expect, it } from 'vitest'
import { gen, property } from '@anomaly/tear/pbt'
import { createVitestPropTest, propTest } from '@anomaly/tear/pbt/vitest'
import { ledger, txn } from '@test/factories'
import { indexLedger } from '@/lib/model/ledger'
import { pairKey, possibleDuplicates } from '@/lib/model/duplicates'

/**
 * A property that fails today because of issue #6: it.fails, so the gate
 * stays green while the bug is real, and a warning names it in every run.
 */
const knownBug6 = createVitestPropTest((name, fn, timeout) =>
  it.fails(
    name,
    async () => {
      console.warn(
        `KNOWN BUG #6 still present (expected failure): ${name}. https://github.com/blazewalker59/budgy/issues/6`,
      )
      await fn()
    },
    timeout,
  ),
)

const account = 'Joint Checking (0001)'
const uploaded = txn({
  date: '2026-10-01',
  account,
  store: 'Shellpoint',
  amount: 210_000,
})
const synced = txn({
  date: '2026-10-01',
  account,
  store: 'Ach Pmt Newrez-shellpoint',
  amount: 210_000,
  synced: true,
})

describe('possible duplicates', () => {
  it('pairs a synced purchase with one already here of the same amount', () => {
    const pairs = possibleDuplicates(
      indexLedger(ledger({ txns: [uploaded, synced] })),
    )
    expect(pairs).toEqual([
      { goes: synced, stays: uploaded, key: pairKey(synced.id, uploaded.id) },
    ])
  })

  it('takes the nearest date, and never pairs one purchase twice', () => {
    const near = { ...uploaded, id: 'near', date: '2026-10-02' }
    const far = { ...uploaded, id: 'far', date: '2026-09-29' }
    const again = { ...synced, id: 'again', date: '2026-10-02' }
    const pairs = possibleDuplicates(
      indexLedger(ledger({ txns: [far, near, synced, again] })),
    )
    expect(pairs.map((p) => [p.goes.id, p.stays.id])).toEqual([
      ['again', 'near'],
      [synced.id, 'far'],
    ])
  })

  it('pairs a starting purchase with an upload under another name; the upload stays', () => {
    const seeded = txn({
      date: '2026-09-30',
      account: 'Blaze Apple Card',
      store: 'ChatGPT',
      amount: 2000,
      starting: true,
    })
    const posted = {
      ...seeded,
      id: 'posted',
      store: 'Openai *chatgpt Subscr',
      description: 'Openai *chatgpt Subscr',
      starting: undefined,
    }
    const coffee = {
      ...seeded,
      id: 'coffee',
      date: '2026-10-02',
      store: 'Starbucks',
      description: 'Starbucks',
    }
    const pairs = possibleDuplicates(
      indexLedger(ledger({ txns: [seeded, coffee, posted] })),
    )
    expect(pairs.map((p) => [p.goes.id, p.stays.id])).toEqual([
      [seeded.id, 'posted'],
    ])
  })

  it('pairs the very same row twice, but not two purchases from one source', () => {
    const clean = txn({
      date: '2026-10-01',
      account: 'Alex Apple Card',
      store: 'In *clean And Kind Com',
      amount: 28_000,
    })
    const again = { ...clean, id: 'again' }
    const other = {
      ...clean,
      id: 'other',
      store: 'T3 Chat',
      description: 'T3 Chat',
    }
    expect(
      possibleDuplicates(indexLedger(ledger({ txns: [clean, again] }))),
    ).toHaveLength(1)
    expect(
      possibleDuplicates(indexLedger(ledger({ txns: [clean, other] }))),
    ).toEqual([])
  })
})

/** Up to 7 purchases over 2 Accounts, 2 amounts, 5 nearby days and 3 Stores. */
const purchases = gen
  .array(
    gen.record({
      account: gen.constantFrom('Blaze Apple Card', 'Joint Checking (0001)'),
      amount: gen.constantFrom(2000, 2100),
      date: gen.constantFrom(
        '2026-10-01',
        '2026-10-02',
        '2026-10-04',
        '2026-10-05',
        '2026-10-09',
      ),
      store: gen.constantFrom('Shellpoint', 'Ach Pmt Shellpoint', 'Kroger'),
      starting: gen.bool(),
      synced: gen.bool(),
    }),
    { maxLength: 7 },
  )
  .map((rows) =>
    rows.map((r, i) =>
      txn({
        ...r,
        id: `p${i}`,
        description: r.store,
        starting: r.starting || undefined,
        synced: r.synced || undefined,
      }),
    ),
  )
const days = (a: string, b: string) =>
  Math.abs(Date.parse(a) - Date.parse(b)) / 86_400_000

describe('possible duplicates, for any purchases', () => {
  propTest(
    'pairs are same-Account, same-amount, near, distinct, never synced twice or kept',
    property(
      purchases,
      gen.array(gen.int({ min: 0, max: 6 }), { maxLength: 2 }),
      (txns, keptAt, cx) => {
        const kept = keptAt.flatMap((i) =>
          txns[i] && txns[i + 1] ? [pairKey(txns[i].id, txns[i + 1].id)] : [],
        )
        const pairs = possibleDuplicates(indexLedger(ledger({ txns, kept })))
        cx.collect(pairs.length ? `${Math.min(pairs.length, 3)} pairs` : 'none')
        const seen = new Set<string>()
        for (const { goes, stays, key } of pairs) {
          expect(goes.id, 'not-itself').not.toBe(stays.id)
          expect(key, 'key-either-order').toBe(pairKey(stays.id, goes.id))
          expect(pairKey(goes.id, stays.id), 'pairKey-symmetric').toBe(key)
          expect(goes.account, 'same-account').toBe(stays.account)
          expect(goes.amount, 'same-amount').toBe(stays.amount)
          expect(days(goes.date, stays.date), 'near').toBeLessThanOrEqual(3)
          expect(!!goes.synced && !!stays.synced, 'not-both-synced').toBe(false)
          expect(kept, 'not-kept').not.toContain(key)
          for (const id of [goes.id, stays.id]) {
            expect(seen.has(id), 'one-pair-per-purchase').toBe(false)
            seen.add(id)
          }
        }
      },
    ),
  )

  // KNOWN BUG #6 (https://github.com/blazewalker59/budgy/issues/6): ties
  // have no tie-break, so three identical purchases pair differently in
  // another order. This runs as an expected failure, pinned to the issue's
  // minimal case so it fails every run, and says so in the output. Once #6
  // is fixed it goes red: make it a plain propTest and keep the .example.
  knownBug6(
    'KNOWN BUG #6: the pairs found don’t depend on the order purchases come in',
    property(
      purchases,
      gen.array(gen.int({ min: 0, max: 100 }), { minLength: 7, maxLength: 7 }),
      (txns, ranks, cx) => {
        const shuffled = txns
          .map((t, i) => ({ t, rank: ranks[i] }))
          .sort((a, b) => a.rank - b.rank)
          .map(({ t }) => t)
        const keys = (list: typeof txns) =>
          possibleDuplicates(indexLedger(ledger({ txns: list }))).map(
            (p) => p.key,
          )
        const found = keys(txns)
        cx.collect(found.length ? 'pairs' : 'none')
        expect(keys(shuffled), 'order-invariant').toEqual(found)
      },
    ).example([
      // Three copies of one purchase; the second comes last when shuffled.
      ['p0', 'p1', 'p2'].map((id) =>
        txn({
          id,
          date: '2026-10-01',
          account: 'Blaze Apple Card',
          store: 'Shellpoint',
          description: 'Shellpoint',
          amount: 2000,
          starting: undefined,
          synced: undefined,
        }),
      ),
      [0, 1, 0, 0, 0, 0, 0],
    ]),
  )
})
