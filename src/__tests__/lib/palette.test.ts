// One look in two places: the iPhone app's colors (native/src/ui) are the
// source, and the website's stylesheet has to say the same.
import { readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { LABEL_COLORS } from '@/lib/model/labels'
import { PALETTE } from '@/lib/palette'

const src = join(__dirname, '..', '..')
const read = (...p: Array<string>) => readFileSync(join(src, ...p), 'utf8')
const css = read('styles.css')
const rust = read('..', 'native', 'src', 'ui', 'palette.rs')

type Mode = 'light' | 'dark'
const MODES = ['light', 'dark'] as const

/** The website's custom properties in one mode. */
function web(mode: Mode): Map<string, string> {
  const block = (
    mode === 'light' ? /\n?:root \{([^}]*)\}/ : /\n\.dark \{([^}]*)\}/
  ).exec(css)![1]
  return new Map(
    [...block.matchAll(/--([a-z0-9-]+):\s*([^;]+);/g)].map((m) => [m[1], m[2]]),
  )
}

/** The app's `BLACK` in one mode, by its own names. */
function app(mode: Mode) {
  const black = rust.slice(rust.indexOf('pub const BLACK'))
  const start = black.indexOf(`    ${mode}: Shades {`)
  const block = black.slice(start, black.indexOf('\n    },', start))
  const hex = (s: string) =>
    [...s.matchAll(/0x([0-9a-f]{6})/g)].map((m) => `#${m[1]}`)
  const one = new Map<string, string>()
  const many = new Map<string, Array<string>>()
  for (const m of block.matchAll(
    /^ {8}([a-z_]+): (0x[0-9a-f]{6}|\[[0-9a-fx, ]+\]),$/gm,
  ))
    if (m[2].startsWith('[')) many.set(m[1], hex(m[2]))
    else one.set(m[1], hex(m[2])[0])
  // The light ones are written once, after both palettes.
  const from =
    mode === 'light'
      ? rust.indexOf('const LIGHT_LABELS')
      : rust.indexOf('labels: [\n', rust.indexOf('pub const BLACK'))
  const labels = hex(rust.slice(from, from + 700)).slice(0, 20)
  return { one, many, labels }
}

const channels = (hex: string) =>
  [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255)
const luminance = (hex: string) => {
  const [r, g, b] = channels(hex).map((c) =>
    c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4,
  )
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}
const contrast = (a: string, b: string) => {
  const [x, y] = [luminance(a), luminance(b)].sort((m, n) => n - m)
  return (x + 0.05) / (y + 0.05)
}

describe.each(MODES)('the website’s %s colors', (mode) => {
  const ours = web(mode)
  const theirs = app(mode)

  it('are the app’s', () => {
    expect(theirs.one.size).toBeGreaterThan(18)
    for (const [name, color] of theirs.one) {
      // The shadow is one value with its blur here (--shadow-soft).
      if (name === 'shadow') continue
      const key = name === 'ink' ? 'foreground' : name.replaceAll('_', '-')
      expect([name, ours.get(key)]).toEqual([name, color])
    }
    const lists = { heat: 'heat', mix: 'mix', kinds: 'kind', lines: 'line' }
    for (const [name, key] of Object.entries(lists))
      theirs.many
        .get(name)!
        .forEach((color, i) =>
          expect([name, i, ours.get(`${key}-${i + 1}`)]).toEqual([
            name,
            i,
            color,
          ]),
        )
  })

  it('name labels alike', () => {
    const order = [...rust.matchAll(/LABELS[^=]*= \[([^\]]+)\]/g)][0][1].match(
      /[a-z]+/g,
    )! as Array<keyof typeof LABEL_COLORS>
    order.forEach((name, i) => {
      const { bg, fg } = LABEL_COLORS[name][mode]
      expect([name, bg, fg]).toEqual([
        name,
        ...theirs.labels.slice(i * 2, i * 2 + 2),
      ])
    })
  })

  it('are the ones used before the stylesheet loads', () => {
    for (const [name, color] of Object.entries(PALETTE[mode]))
      expect([name, ours.get(name)]).toEqual([name, color])
  })

  it('can be read', () => {
    const c = (name: string) => ours.get(name)!
    for (const ground of ['background', 'surface'])
      for (const words of [
        'foreground',
        'muted',
        'accent',
        'over',
        'planned',
        'need',
        'nice',
        'fluff',
      ])
        expect([ground, words, contrast(c(ground), c(words)) >= 4.5]).toEqual([
          ground,
          words,
          true,
        ])
    for (const fill of ['accent', 'over'])
      expect(contrast(c(fill), c('on-accent'))).toBeGreaterThanOrEqual(4.5)
  })
})

describe('colors', () => {
  const files = ['components', 'routes', 'lib'].flatMap((dir) =>
    readdirSync(join(src, dir), { recursive: true, encoding: 'utf8' })
      .filter((f) => /\.tsx?$/.test(f))
      .map((f) => join(dir, f)),
  )
  // The stylesheet's stand-ins, labels people chose, and the names the
  // app's API has always sent.
  const allowed = new Set([
    'lib/palette.ts',
    'lib/model/labels.ts',
    'lib/format.ts',
  ])

  it('come from the stylesheet, never written into a screen', () => {
    const named =
      /\b(?:bg|text|border|ring|fill|stroke|from|to|shadow|outline|accent|divide)-(?:black|white|slate|gray|zinc|neutral|stone|red|orange|amber|yellow|lime|green|emerald|teal|cyan|sky|blue|indigo|violet|purple|fuchsia|pink|rose)\b/
    const written = files.filter((f) => {
      if (allowed.has(f)) return false
      const text = read(f).replace(/^\s*(?:\*|\/\/).*$/gm, '')
      return /#[0-9a-fA-F]{6}\b|\brgba?\(/.test(text) || named.test(text)
    })
    expect(files.length).toBeGreaterThan(100)
    expect(written).toEqual([])
  })

  it('all exist', () => {
    const known = new Set(
      [...css.matchAll(/--color-([a-z0-9-]+):/g)].map((m) => m[1]),
    )
    const vars = new Set([...css.matchAll(/--([a-z0-9-]+):/g)].map((m) => m[1]))
    const missing = files.flatMap((f) =>
      [...read(f).matchAll(/var\(--([a-z0-9-]+)\)/g)]
        .map((m) => m[1])
        .filter((v) => !vars.has(v) && !known.has(v))
        .map((v) => `${f}: ${v}`),
    )
    expect(
      missing.filter(
        (m) => !/radix|label-|ts-chart|viewport|demo-banner|font-/.test(m),
      ),
    ).toEqual([])
  })
})
