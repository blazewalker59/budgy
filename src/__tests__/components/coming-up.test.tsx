// @vitest-environment jsdom
import { afterEach, describe, expect, it } from 'vitest'
import { cleanup, render, screen, within } from '@testing-library/react'
import { plan } from '../_setup/factories'
import type { Occurrence } from '@/lib/model/plans'
import type { Unpaid } from '@/lib/model/unpaid'
import { ComingUp } from '@/components/month/ComingUp'
import { dueKey } from '@/lib/model/unpaid'

afterEach(cleanup)

const due = (name: string, date: string, amount: number): Occurrence => ({
  plan: plan({ id: name, name, amount }),
  due: date,
  paidBy: null,
})

describe('ComingUp', () => {
  it('groups due dates by month, each with its total', () => {
    const tires = due('New Tires', '2026-11-07', 100_000)
    const trash = due('Trash', '2026-11-10', 3_000)
    const open = new Map<string, Unpaid>([
      [dueKey(tires), { why: 'late' }],
      [dueKey(trash), { why: 'posting' }],
    ])
    render(
      <ComingUp
        today="2026-11-16"
        open={open}
        items={[
          tires,
          trash,
          due('iCloud+', '2026-11-21', 1_000),
          due('Tithe', '2026-12-02', 20_200),
        ]}
      />,
    )
    expect(screen.getAllByRole('region').map((g) => g.ariaLabel)).toEqual([
      'November 2026',
      'December 2026',
    ])
    const now = screen.getByRole('region', { name: 'November 2026' })
    expect(within(now).getByRole('heading').textContent).toContain('$1,040')
    expect(within(now).getByText('in 5 days')).toBeTruthy()
    // Only the one nothing explains.
    expect(within(now).getAllByText('overdue')).toHaveLength(1)
  })
})
