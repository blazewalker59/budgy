/** Compact building blocks shared by every screen. */

import { ChevronRight } from 'lucide-react'
import { cn } from '@/lib/utils'

export function Stat({
  label,
  value,
  detail,
  tone,
  tappable,
  children,
}: {
  label: string
  value: string
  detail?: string
  tone?: 'over' | 'planned' | 'good'
  /** Shows it opens more, with a chevron by the label. */
  tappable?: boolean
  children?: React.ReactNode
}) {
  return (
    <div className="min-w-0 py-1">
      <p className="flex items-center gap-0.5 text-xs font-semibold text-muted">
        <span className="truncate">{label}</span>
        {tappable && (
          <ChevronRight size={12} className="shrink-0" aria-hidden />
        )}
      </p>
      <p className="text-2xl font-extrabold leading-tight tracking-tight">
        {value}
      </p>
      {detail && (
        <p
          className={cn(
            'text-xs text-muted',
            tone === 'over' && 'font-semibold text-over',
            tone === 'planned' && 'font-semibold text-planned',
            tone === 'good' && 'font-semibold text-good',
          )}
        >
          {detail}
        </p>
      )}
      {children}
    </div>
  )
}

/** A named group: its heading on a rule, then its rows. */
export function Section({
  title,
  note,
  action,
  children,
  className,
}: {
  title: string
  /** What the title alone doesn't say: a count, the dates. */
  note?: string
  action?: React.ReactNode
  children: React.ReactNode
  className?: string
}) {
  return (
    <section className={className}>
      <div className="head">
        <h2>
          {title}
          {note && (
            <span className="ml-2 text-xs font-normal text-muted">{note}</span>
          )}
        </h2>
        {action}
      </div>
      {children}
    </section>
  )
}

/** A screen's (or a card's) parts, the one showing underlined. */
export function Tabs<T extends string>({
  value,
  options,
  onChange,
  label,
  size = 'lg',
}: {
  value: T
  options: ReadonlyArray<{ value: T; label: string }>
  onChange: (value: T) => void
  label: string
  /** `lg` names the screen itself. */
  size?: 'lg' | 'sm'
}) {
  return (
    <div
      role="radiogroup"
      aria-label={label}
      className={cn(
        'flex max-w-full overflow-x-auto [scrollbar-width:none]',
        size === 'lg' ? 'gap-5 max-[360px]:gap-3.5' : 'gap-4',
      )}
    >
      {options.map((o) => (
        <button
          key={o.value}
          type="button"
          role="radio"
          aria-checked={value === o.value}
          onClick={() => onChange(o.value)}
          className={tabClass(value === o.value, size)}
        >
          {o.label}
        </button>
      ))}
    </div>
  )
}

/** One of Tabs, for a tab list that builds its own. */
export const tabClass = (on: boolean, size: 'lg' | 'sm') =>
  cn(
    'shrink-0 border-b-2 whitespace-nowrap focus-visible:-outline-offset-2',
    size === 'lg'
      ? 'pb-0.5 text-lg font-extrabold tracking-tight max-[360px]:text-base'
      : 'py-1 text-[13px] font-semibold',
    on
      ? 'border-accent text-foreground'
      : 'border-transparent text-muted hover:text-foreground',
  )

/** A row of choices, one selected. */
export function Segmented<T extends string>({
  value,
  options,
  onChange,
  label,
}: {
  value: T
  options: ReadonlyArray<{ value: T; label: string }>
  onChange: (value: T) => void
  label: string
}) {
  return (
    <div
      role="radiogroup"
      aria-label={label}
      className="flex w-fit max-w-full flex-wrap gap-1.5"
    >
      {options.map((o) => (
        <button
          key={o.value}
          type="button"
          role="radio"
          aria-checked={value === o.value}
          onClick={() => onChange(o.value)}
          className={cn(
            // An option never wraps ("Money in"); a crowded row wraps instead.
            'rounded-full border px-2.5 py-0.5 text-xs font-semibold whitespace-nowrap pointer-coarse:min-h-8 pointer-coarse:px-3',
            value === o.value
              ? 'border-accent bg-accent text-on-accent'
              : 'border-rim text-foreground hover:bg-accent-soft',
          )}
        >
          {o.label}
        </button>
      ))}
    </div>
  )
}
