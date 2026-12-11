import { expect } from 'vitest'
import { gen, property } from '@anomaly/tear/pbt'
import { propTest } from '@anomaly/tear/pbt/vitest'
import { decryptAccess, encryptAccess, openAccess } from '@/lib/updates/crypto'

/** Three distinct 32-byte keys, base64 as BANK_CONNECTION_KEY holds them. */
const KEYS = [1, 2, 3].map((n) =>
  btoa(String.fromCharCode(...new Uint8Array(32).fill(n))),
)
const key = gen.int({ min: 0, max: KEYS.length - 1 })
/** Household and connection, as `simplefin:<household>:<connection>`. */
const context = gen
  .tuple(gen.constantFrom('a', 'b'), gen.constantFrom('1', '2'))
  .map(([h, c]) => `simplefin:${h}:${c}`)
const access = gen.string({ maxLength: 40, charset: 'ascii_printable' })

const bytes = (b64: string) =>
  Uint8Array.from(atob(b64), (c) => c.charCodeAt(0))
const base64 = (value: Uint8Array) => btoa(String.fromCharCode(...value))
const refused = (p: Promise<unknown>) =>
  p.then(
    () => false,
    () => true,
  )

propTest(
  'a sealed credential opens only with its key and context',
  property(
    access,
    key,
    key,
    context,
    context,
    async (x, k, k2, ctx, ctx2, cx) => {
      cx.collect(k === k2 && ctx === ctx2 ? 'same key and context' : 'other')
      const sealed = await encryptAccess(x, KEYS[k], ctx)
      expect(await decryptAccess(sealed, KEYS[k], ctx), 'round-trip').toBe(x)
      if (k !== k2 || ctx !== ctx2)
        expect(
          await refused(decryptAccess(sealed, KEYS[k2], ctx2)),
          'other-key-or-context-refused',
        ).toBe(true)
    },
  ),
)

propTest(
  'during a rotation the previous key still opens, and reseals under the current one',
  property(
    access,
    key,
    gen.int({ min: 1, max: 2 }),
    context,
    async (x, old, step, ctx, cx) => {
      const current = KEYS[(old + step) % KEYS.length]
      const previous = KEYS[old]
      const underOld = await encryptAccess(x, previous, ctx)
      const opened = await openAccess(underOld, { current, previous }, ctx)
      cx.collect(x === '' ? 'empty' : 'non-empty')
      expect(opened.access, 'opens-under-previous').toBe(x)
      expect(opened.resealed, 'resealed').toBeDefined()
      expect(
        await decryptAccess(opened.resealed!, current, ctx),
        'reseal-opens',
      ).toBe(x)
      const underNew = await encryptAccess(x, current, ctx)
      expect(
        await openAccess(underNew, { current, previous }, ctx),
        'no-reseal',
      ).toEqual({
        access: x,
      })
    },
  ),
)

propTest(
  'a ciphertext with any byte changed never opens',
  property(
    access,
    key,
    gen.bool(),
    gen.int({ min: 0, max: 200 }),
    gen.int({ min: 1, max: 255 }),
    async (x, k, inIv, at, flip, cx) => {
      const [version, iv, body] = (
        await encryptAccess(x, KEYS[k], 'simplefin:a:1')
      ).split('.')
      const part = bytes(inIv ? iv : body)
      part[at % part.length] ^= flip
      cx.collect(
        inIv
          ? 'iv'
          : at % part.length >= part.length - 16
            ? 'tag'
            : 'ciphertext',
      )
      const tampered = inIv
        ? `${version}.${base64(part)}.${body}`
        : `${version}.${iv}.${base64(part)}`
      expect(
        await refused(decryptAccess(tampered, KEYS[k], 'simplefin:a:1')),
        'tamper-refused',
      ).toBe(true)
    },
  ),
)
