import { describe, expect, it } from 'vitest'
import { gen, property } from '@anomaly/tear/pbt'
import { propTest } from '@anomaly/tear/pbt/vitest'
import {
  compactDollars,
  dollars,
  money,
  parseDollars,
  shortDollars,
  signedDollars,
} from '@/lib/model/money'

/** Cents in −$100,000..$100,000, and whole dollars in the same range. */
const cents = gen.int({ min: -10_000_000, max: 10_000_000 })
const wholeDollars = gen
  .int({ min: -100_000, max: 100_000 })
  .map((d) => d * 100)

describe('money', () => {
  propTest(
    'parseDollars reads back what money and dollars print',
    property(cents, wholeDollars, (c, whole, cx) => {
      cx.collect(c < 0 ? 'negative' : c === 0 ? 'zero' : 'positive')
      expect(parseDollars(money(c)), 'money-round-trip').toBe(c)
      expect(parseDollars(dollars(whole)), 'dollars-round-trip').toBe(whole)
    }),
  )

  propTest(
    'signedDollars is signed exactly when the rounded dollars are not zero',
    property(cents, (c, cx) => {
      const rounded = Math.round(c / 100)
      cx.collect(rounded === 0 ? 'rounds to zero' : 'signed')
      const text = signedDollars(c)
      const sign = text.startsWith('+') ? 1 : text.startsWith('−') ? -1 : 0
      expect(sign, 'sign-iff-nonzero').toBe(Math.sign(rounded) || 0)
      expect(text.replace(/^[+−]/, ''), 'magnitude').toBe(dollars(Math.abs(c)))
    }),
  )

  propTest(
    'parseDollars never throws and returns whole cents or null',
    property(
      gen.stringOf(gen.constantFrom(...'0123456789$,.- -+eE xa'.split('')), {
        maxLength: 12,
      }),
      (text, cx) => {
        const parsed = parseDollars(text)
        cx.collect(parsed === null ? 'null' : 'number')
        if (parsed !== null)
          expect(Number.isSafeInteger(parsed), 'whole-cents').toBe(true)
      },
    ),
  )

  it('formats cents', () => {
    expect(dollars(123_456)).toBe('$1,235')
    expect(money(123_456)).toBe('$1,234.56')
    expect(signedDollars(20)).toBe('$0')
  })

  it('formats compactly for axes and small tiles', () => {
    expect(compactDollars(85_000)).toBe('$850')
    expect(compactDollars(123_456)).toBe('$1.23K')
    expect(compactDollars(1_360_000)).toBe('$13.6K')
  })
})

describe('shortDollars', () => {
  it('stays exact under $100k, then shortens', () => {
    expect(shortDollars(99_999_00)).toBe('$99,999')
    expect(shortDollars(302_611_00)).toBe('$303K')
    expect(shortDollars(1_061_489_00)).toBe('$1.06M')
    expect(shortDollars(-302_611_00)).toBe('-$303K')
  })
})
