/**
 * Bills alone, a year ahead: what's paid every month, and stacked on it
 * what isn't, so a heavy month and its reason stand out. The picked month
 * is the solid one.
 */

import { barY, defineChart } from '@tanstack/charts'
import { Chart } from '@tanstack/charts/react'
import { scaleBand } from '@tanstack/charts/scales/band'
import { scaleLinear } from '@tanstack/charts/scales/linear'
import { tooltip } from '@tanstack/charts/tooltip'
import { useMemo } from 'react'
import { CHART_COLORS, ChartCard } from './ChartCard'
import type { BillMonth } from '@/lib/model/billGroups'
import { monthLabel } from '@/lib/model/dates'
import { dollars } from '@/lib/model/money'

const faded = (color: string) => `color-mix(in srgb, ${color} 45%, transparent)`

export function BillsChart({
  months,
  picked,
  onPick,
  caption,
}: {
  months: Array<BillMonth>
  picked: string
  onPick: (month: string) => void
  /** What the picked month has in it. */
  caption: React.ReactNode
}) {
  const definition = useMemo(
    () =>
      defineChart({
        marks: [
          barY(months, {
            id: 'monthly',
            x: 'month',
            y1: () => 0,
            y2: (m) => m.monthly / 100,
            key: 'month',
            fill: (m) =>
              m.month === picked
                ? CHART_COLORS.muted
                : faded(CHART_COLORS.muted),
            radius: 2,
          }),
          barY(
            months.filter((m) => m.rest > 0),
            {
              id: 'rest',
              x: 'month',
              y1: (m) => m.monthly / 100,
              y2: (m) => (m.monthly + m.rest) / 100,
              key: 'month',
              fill: (m) =>
                m.month === picked
                  ? CHART_COLORS.planned
                  : faded(CHART_COLORS.planned),
              radius: 2,
            },
          ),
        ],
        scales: {
          x: {
            scale: () => scaleBand<string>().padding(0.2),
            axis: {
              ticks: { format: (m: string) => monthLabel(m).slice(0, 3) },
            },
          },
          y: {
            scale: scaleLinear,
            nice: true,
            grid: true,
            axis: {
              ticks: { count: 4, format: (v: number) => dollars(v * 100) },
            },
          },
        },
        tooltip: {
          use: tooltip,
          format(point) {
            const m = point.datum as BillMonth
            return `${monthLabel(m.month, true)}\n${dollars(m.monthly + m.rest)}`
          },
        },
      }),
    [months, picked],
  )
  return (
    <ChartCard caption={caption}>
      <Chart
        definition={definition}
        height={170}
        initialWidth={360}
        onSelect={(point) => point && onPick((point.datum as BillMonth).month)}
        ariaLabel={`Bills for the next ${months.length} months: ${months
          .map((m) => `${monthLabel(m.month)} ${dollars(m.monthly + m.rest)}`)
          .join(', ')}`}
      />
    </ChartCard>
  )
}
