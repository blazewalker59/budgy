// A Category has one icon, on the website and in the iPhone app.
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { expect, it } from 'vitest'
import { glyphBody, glyphOf } from '@/lib/model/glyphs'

const root = join(__dirname, '..', '..', '..')
const rust = (f: string) =>
  readFileSync(join(root, 'native', 'src', 'ui', f), 'utf8')

const drawn = new Map(
  [
    ...rust('icons.rs').matchAll(/line!\(([A-Z]+), "[^"]+", r#"(.*?)"#\);/g),
  ].map((m) => [m[1].toLowerCase(), m[2]]),
)

it('finds the same icon for the same word', () => {
  const lines = [...rust('glyphs.rs').matchAll(/\(&([A-Z]+), &\[([^\]]+)\]\)/g)]
  expect(lines.length).toBeGreaterThan(25)
  const taken = new Set<string>()
  for (const [, icon, words] of lines)
    for (const key of [...words.matchAll(/"([^"]+)"/g)].map((m) => m[1])) {
      const word = key.replace('*', '')
      // An earlier, broader line may have this word already.
      if (
        [...taken].some((t) =>
          t.endsWith('*') ? word.startsWith(t.slice(0, -1)) : word === t,
        )
      )
        continue
      expect([word, glyphOf(word)]).toEqual([word, icon.toLowerCase()])
      taken.add(key)
    }
  expect(glyphOf('Uncategorized')).toBe('tag')
})

it('draws it the same', () => {
  for (const name of [
    'Groceries',
    'Pets',
    'Kids',
    'Mortgage',
    'Shopping',
    'Zzz',
    'Subscriptions',
    'Travel',
    'Big Purchases',
  ])
    expect(glyphBody(glyphOf(name))).toBe(drawn.get(glyphOf(name)))
  const nav = readFileSync(
    join(root, 'src/components/shared/Glyph.tsx'),
    'utf8',
  )
  for (const place of ['overview', 'spending', 'plan', 'accounts'])
    expect(nav).toContain(drawn.get(place)!)
})
