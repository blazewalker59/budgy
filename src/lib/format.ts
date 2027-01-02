import type { Tag } from '@/lib/model/types'

export const TAG_BG: Record<Tag, string> = {
  need: 'bg-need',
  nice: 'bg-nice',
  fluff: 'bg-fluff',
}

/** The same tag colors, for SVG fills and inline styles. */
export const TAG_FILL: Record<Tag, string> = {
  need: 'var(--color-need)',
  nice: 'var(--color-nice)',
  fluff: 'var(--color-fluff)',
}

/**
 * Whose Account, as a dot color. The same name always maps to the same
 * palette color; no Household's people are special-cased.
 */
export function ownerColor(owner: string): string {
  let hash = 0
  for (const char of owner)
    hash = (Math.imul(hash, 31) + char.charCodeAt(0)) >>> 0
  return MIX[hash % MIX.length]
}

/** Tag names short enough for a narrow select. */
export const TAG_SHORT: Record<Tag, string> = {
  need: 'Need',
  nice: 'Nice',
  fluff: 'Fluff',
}

/**
 * What the API calls each of a chart's colors, in order, and the rest: the
 * iPhone app knows them by these and draws its own (WEB_MIX in
 * native/src/ui/palette.rs), so they don't change. Screens use MIX.
 */
export const MIX_COLORS = [
  '#2f7fc1',
  '#d1497f',
  '#d39a2a',
  '#1f9a78',
  '#7d5cf0',
  '#e0663f',
  '#3db3c9',
  '#9b7a2a',
  '#6c9a3a',
]
export const MIX_REST = '#8a8f93'

/** Distinct colors for Categories in a chart, in order, and the rest. */
export const MIX = MIX_COLORS.map((_, i) => `var(--mix-${i + 1})`)
export const REST = 'var(--rest)'

/** One kind's Accounts, told apart; the last is any past them. */
export const ACCOUNT_LINES = [1, 2, 3, 4, 5, 6, 7, 8].map(
  (i) => `var(--line-${i})`,
)

/** Each kind of Account one color, wherever it's charted (accounts/AccountsChart). */
export const ACCOUNT_GROUP_COLORS: Record<string, string> = {
  Cash: 'var(--kind-1)',
  'Credit cards': 'var(--kind-2)',
  Investments: 'var(--kind-3)',
  Retirement: 'var(--kind-4)',
  Education: 'var(--kind-5)',
  'Home & property': 'var(--kind-6)',
  Loans: 'var(--kind-7)',
  Other: 'var(--kind-8)',
}

/** The parts of take-home pay on the Budget (charts/IncomeChart). */
export const SPLIT_LABELS = {
  everyday: 'Everyday',
  housing: 'Housing',
  planned: 'Planned bills',
  left: 'Left over',
} as const

export const SPLIT_COLORS = {
  everyday: 'var(--color-accent)',
  housing: 'var(--color-need)',
  planned: 'var(--color-planned)',
  left: 'var(--color-border)',
} as const
