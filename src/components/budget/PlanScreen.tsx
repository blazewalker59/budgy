/**
 * Plan, in two tabs: the Budget (Targets against typical months and
 * take-home pay) and Bills (Planned Expenses and the months they make
 * heavy). Of the Lens it uses only the person: their typical months against
 * the household's Targets.
 */

import { useNavigate } from '@tanstack/react-router'
import { BudgetScreen } from './BudgetScreen'
import type { Lens } from '@/lib/model/lens'
import { LensBar } from '@/components/lens/LensBar'
import { Tabs } from '@/components/shared/Layout'
import { UpcomingScreen } from '@/components/upcoming/UpcomingScreen'

type Tab = 'budget' | 'bills'

const TABS: ReadonlyArray<{ value: Tab; label: string }> = [
  { value: 'budget', label: 'Budget' },
  { value: 'bills', label: 'Bills' },
]

export function PlanScreen({ lens, tab }: { lens: Lens; tab: Tab }) {
  const navigate = useNavigate({ from: '/plan' })
  const owner = lens.people?.length === 1 ? lens.people[0] : undefined
  return (
    <div className="space-y-5">
      <div className="space-y-2">
        <h1 className="sr-only">Plan</h1>
        <Tabs
          label="Plan section"
          value={tab}
          options={TABS}
          onChange={(t) =>
            void navigate({
              search: (s) => ({ ...s, tab: t === 'budget' ? undefined : t }),
            })
          }
        />
        {tab === 'budget' && (
          <LensBar
            page="/plan"
            // One person's typical months, or everyone's: never two.
            unused={(f) => f.type === 'person' && !owner}
          />
        )}
      </div>
      {tab === 'bills' ? <UpcomingScreen /> : <BudgetScreen owner={owner} />}
    </div>
  )
}
