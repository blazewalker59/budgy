/**
 * The bank's own categories ("Restaurants") that aren't one of the
 * Household's, and what each means. Choosing one files its purchases still
 * Uncategorized, and every later import, there (docs/adr/0013).
 */
import {
  useBankCategories,
  useFileBankCategory,
} from '@/lib/ledger/useBankCategories'
import { dollars } from '@/lib/model/money'
import { CategorySelect } from '@/components/shared/CategorySelect'

export function BankCategories({ limit }: { limit?: number }) {
  const list = useBankCategories()
  const file = useFileBankCategory()
  if (list.isError)
    return (
      <p role="alert" className="text-xs text-over">
        {list.error.message}
      </p>
    )
  const rows = list.data ?? []
  if (!rows.length) return null
  const shown = limit ? rows.slice(0, limit) : rows
  return (
    <section>
      <h2 className="head">From your bank</h2>
      <ul className="divide-y divide-border">
        {shown.map((c) => (
          <li
            key={c.name}
            className="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-2 py-1.5 text-[13px]"
          >
            <span className="min-w-0">
              <span className="block truncate font-semibold">{c.name}</span>
              <span className="block text-[11px] text-muted">
                {c.purchases} {c.purchases === 1 ? 'purchase' : 'purchases'} ·{' '}
                {dollars(c.spent)}
                {c.unsorted > 0 && ` · ${c.unsorted} to categorize`}
              </span>
            </span>
            <CategorySelect
              value={c.means ?? ''}
              label={`Category for ${c.name}`}
              className="w-44"
              onChange={(category) => file.mutate({ name: c.name, category })}
            />
          </li>
        ))}
      </ul>
    </section>
  )
}
