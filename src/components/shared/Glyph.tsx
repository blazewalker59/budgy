/** Line icons the iPhone app draws too, in the color of the words by them. */
import type { Tag } from '@/lib/model/types'
import { glyphBody, glyphOf } from '@/lib/model/glyphs'
import { TAG_LABELS } from '@/lib/model/types'
import { cn } from '@/lib/utils'

const NAV = {
  overview:
    '<path d="M4 13a8 8 0 1 1 16 0"/><path d="M12 13l3.5-4"/><path d="M4 18h16"/>',
  spending:
    '<path d="M6 3.5h12v17l-3-2-3 2-3-2-3 2z"/><path d="M9.5 8.5h5M9.5 12.5h5"/>',
  plan: '<rect x="4" y="5" width="16" height="15" rx="2.5"/><path d="M4 10h16M8.5 3v4M15.5 3v4"/>',
  accounts:
    '<rect x="3" y="6" width="18" height="13" rx="2.5"/><path d="M3 10.5h18M7 15h3"/>',
} as const
export type NavGlyph = keyof typeof NAV

/** One of the four places (layout/AppShell). */
export function NavIcon({
  name,
  size = 21,
}: {
  name: NavGlyph
  size?: number
}) {
  return <Line body={NAV[name]} size={size} />
}

const TAG_TEXT: Record<Tag, string> = {
  need: 'text-need',
  nice: 'text-nice',
  fluff: 'text-fluff',
}

/** What a Category is for, in its Tag's color. */
export function CategoryIcon({
  name,
  tag,
  size = 16,
  className,
}: {
  name: string
  tag: Tag
  size?: number
  className?: string
}) {
  return (
    <span
      title={TAG_LABELS[tag]}
      className={cn('shrink-0', TAG_TEXT[tag], className)}
    >
      <Line body={glyphBody(glyphOf(name))} size={size} />
    </span>
  )
}

function Line({ body, size }: { body: string; size: number }) {
  return (
    <svg
      aria-hidden
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={2}
      strokeLinecap="round"
      strokeLinejoin="round"
      // Our own paths, never anything typed in.
      dangerouslySetInnerHTML={{ __html: body }}
    />
  )
}
