import { describe, expect, it } from 'vitest'
import { gen, property } from '@anomaly/tear/pbt'
import { propTest } from '@anomaly/tear/pbt/vitest'
import { parseCsv, parseCsvRecords } from '@/lib/import/csv'

/**
 * A table of up to 5 rows × 4 cells from characters that need quoting, and
 * its RFC 4180 text: every cell quoted, inner quotes doubled. This builds
 * input, it doesn't parse: no second CSV reader.
 */
const cell = gen.stringOf(
  gen.constantFrom('a', 'b', ' ', ',', '"', '\n', '\r\n'),
  {
    maxLength: 4,
  },
)
const table = gen
  .tuple(gen.int({ min: 1, max: 4 }), gen.int({ min: 1, max: 5 }))
  .flatMap(([width, height]) =>
    gen.array(gen.array(cell, { minLength: width, maxLength: width }), {
      minLength: height,
      maxLength: height,
    }),
  )
const quote = (c: string) => `"${c.replaceAll('"', '""')}"`
const csv = (rows: Array<Array<string>>, eol: string) =>
  rows.map((r) => r.map(quote).join(',')).join(eol)

describe('parseCsv', () => {
  propTest(
    'parseCsv reads back any quoted table',
    property(table, gen.constantFrom('\n', '\r\n'), (rows, eol, cx) => {
      cx.collect(
        rows.flat().some((c) => /[\r\n]/.test(c))
          ? 'newline in a cell'
          : 'plain',
      )
      // A row of one empty cell is a blank line, which the reader drops.
      const expected = rows.filter((r) => r.length > 1 || r[0] !== '')
      expect(parseCsv(csv(rows, eol) + eol), 'round-trip').toEqual(expected)
    }),
  )

  propTest(
    'parseCsvRecords keys every row by the header',
    property(table, (rows, cx) => {
      // Blank lines (one empty cell) are dropped before the header is read.
      const [header = [], ...kept] = rows.filter(
        (r) => r.length > 1 || r[0] !== '',
      )
      const unique = new Set(header).size === header.length
      cx.collect(unique ? 'unique header' : 'repeated header')
      const { header: read, records } = parseCsvRecords(csv(rows, '\r\n'))
      expect(read, 'header').toEqual(header)
      expect(records.length, 'one-record-per-row').toBe(kept.length)
      if (unique)
        kept.forEach((r, i) =>
          header.forEach((h, j) =>
            expect(records[i][h], `cell ${i},${h}`).toBe(r[j]),
          ),
        )
    }),
  )

  propTest(
    'parseCsv never throws on arbitrary text',
    property(gen.string({ maxLength: 20, charset: 'ascii' }), (text, cx) => {
      cx.collect(text.includes('"') ? 'has quotes' : 'no quotes')
      const rows = parseCsv(text)
      expect(Array.isArray(rows), 'rows').toBe(true)
    }),
  )

  it('strips a BOM before the header', () => {
    const { header } = parseCsvRecords('﻿Date,Amount\n2026-01-01,-5')
    expect(header).toEqual(['Date', 'Amount'])
  })
})
