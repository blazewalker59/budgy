/**
 * Flow: where the month's money went, as streams from take-home into
 * Housing, planned bills, everyday and what's left, then everyday into
 * Need, Nice and Fluff and their biggest Categories. Narrow, it skips the
 * tags (the colors carry them) and goes straight to the Categories. Hover a
 * stream or a bar for its amount.
 */

import { d3Curve, defineChart, link, rect, text } from '@tanstack/charts'
import { sankeyDiagram } from '@tanstack/charts/network/sankey'
import { Chart } from '@tanstack/charts/react'
import { tooltip } from '@tanstack/charts/tooltip'
import { curveBumpX } from 'd3-shape'
import { useMemo } from 'react'
import { CHART_COLORS, ChartCard, LegendSwatch } from './ChartCard'
import type { FlowKind, FlowLink, MoneyFlow, MoneyNode } from '@/lib/model/flow'
import type { MonthView } from '@/lib/model/month'
import { monthFlow } from '@/lib/model/flow'
import { TAGS, TAG_LABELS } from '@/lib/model/types'
import { compactDollars, dollars } from '@/lib/model/money'
import { TAG_FILL } from '@/lib/format'

const HEIGHT = 360
/** Narrower than this, Flow skips its tag column. */
const NARROW = 520
/** Longest name a narrow chart's last column has room for. */
const NARROW_LABEL = 13

const COLOR: Record<FlowKind, string> = {
  pay: CHART_COLORS.bar,
  left: CHART_COLORS.accent,
  beyond: CHART_COLORS.over,
  housing: 'var(--color-need)',
  planned: CHART_COLORS.planned,
  everyday: CHART_COLORS.foreground,
  rest: CHART_COLORS.muted,
  ...TAG_FILL,
}

/** A stream takes what it ends in, but what's left is only grey. */
const STREAM: Record<FlowKind, string> = { ...COLOR, left: CHART_COLORS.bar }

/** Room a narrow chart's name and amount take, one over the other. */
const LABEL_HEIGHT = 27
/** From a bar to the words moved away from it. */
const LEADER = 14

interface Place {
  key: string
  x: number
  /** The bar's own middle, and where its words go. */
  from: number
  y: number
}

/**
 * Where each bar's words go: beside it, or as far from it as the words
 * above need, and never past the chart's ends.
 */
export function placeLabels(
  bars: ReadonlyArray<{ key: string; x: number; y: number }>,
  height: number,
  room = LABEL_HEIGHT,
): Array<Place> {
  const columns = new Map<number, Array<Place>>()
  for (const b of bars) {
    const column = columns.get(b.x) ?? []
    column.push({ ...b, from: b.y })
    columns.set(b.x, column)
  }
  for (const column of columns.values()) {
    column.sort((a, b) => a.from - b.from)
    let free = room / 2
    for (const p of column) {
      p.y = Math.max(p.y, free)
      free = p.y + room
    }
    free = height - room / 2
    for (const p of [...column].reverse()) {
      p.y = Math.min(p.y, free)
      free = p.y - room
    }
  }
  return [...columns.values()].flat()
}

/** The flow in words, for screen readers. */
function flowSummary(nodes: Array<MoneyNode>): string {
  const of = (column: number) =>
    nodes
      .filter((n) => n.column === column)
      .map((n) => `${n.label} ${dollars(n.value)}`)
      .join(', ')
  return [of(0), of(1), of(2)].filter(Boolean).join('. Then ') + '.'
}

export function FlowChart({
  view,
  takeHome,
}: {
  view: MonthView
  /** Take-home landing this month; null under a Lens. */
  takeHome: number | null
}) {
  const flows = useMemo(
    () => ({
      full: monthFlow(view, takeHome),
      compact: monthFlow(view, takeHome, { compact: true }),
    }),
    [view, takeHome],
  )
  const definition = useMemo(
    () =>
      defineChart(
        ({ width }) => {
          const narrow = width < NARROW
          const flow: MoneyFlow = narrow ? flows.compact : flows.full
          const labelWidth = narrow ? 104 : Math.min(150, width * 0.22)
          const kindOf = new Map(flow.nodes.map((n) => [n.id, n.kind]))
          const label = (l: string) =>
            narrow && l.length > NARROW_LABEL
              ? `${l.slice(0, NARROW_LABEL - 1).trimEnd()}…`
              : l
          return {
            marks: [
              sankeyDiagram({
                id: 'flow',
                nodes: flow.nodes,
                links: flow.links,
                nodeKey: 'id',
                source: 'from',
                target: 'to',
                value: 'value',
                align: 'left',
                nodeSort: null,
                linkSort: null,
                nodeWidth: 10,
                nodePadding: 8,
                inset: { top: 4, bottom: 4, left: 0, right: labelWidth },
                marks: ({ nodes, links }) => {
                  const nodeOf = new Map(nodes.map((n) => [String(n.key), n]))
                  const places = placeLabels(
                    nodes.map((n) => ({ key: String(n.key), x: n.x1, y: n.y })),
                    HEIGHT,
                  )
                  const moved = (p: Place) => Math.abs(p.y - p.from) > 1
                  const wordsAt = (p: Place) =>
                    p.x + (moved(p) ? LEADER + 4 : 6)
                  const at = (p: Place) => nodeOf.get(p.key)!
                  return [
                    link(links, {
                      id: 'streams',
                      x1: 'x1',
                      y1: 'y1',
                      x2: 'x2',
                      y2: 'y2',
                      key: 'key',
                      stroke: (l) =>
                        STREAM[
                          kindOf.get((l.data as FlowLink).to) ?? 'everyday'
                        ],
                      strokeOpacity: 0.3,
                      strokeWidth: (l) => Math.max(1, l.width),
                      lineCap: 'butt',
                      curve: d3Curve(curveBumpX),
                    }),
                    rect(nodes, {
                      id: 'bars',
                      x1: 'x0',
                      x2: 'x1',
                      y1: 'y0',
                      y2: 'y1',
                      key: 'key',
                      color: (n) => n.data.kind,
                      radius: 2,
                      inset: 0,
                    }),
                    ...(narrow
                      ? [
                          link(places.filter(moved), {
                            id: 'leaders',
                            x1: 'x',
                            y1: 'from',
                            x2: (p) => p.x + LEADER,
                            y2: 'y',
                            key: 'key',
                            stroke: (p) => STREAM[at(p).data.kind],
                            strokeOpacity: 0.5,
                            strokeWidth: 1,
                            curve: d3Curve(curveBumpX),
                          }),
                          text(places, {
                            id: 'names',
                            x: wordsAt,
                            y: (p) => p.y - 6,
                            text: (p) => label(at(p).data.label),
                            key: 'key',
                            anchor: 'start',
                            fill: CHART_COLORS.foreground,
                            fontSize: 11,
                            fontWeight: 600,
                          }),
                          text(places, {
                            id: 'amounts',
                            x: wordsAt,
                            y: (p) => p.y + 7,
                            text: (p) => compactDollars(at(p).value),
                            key: 'key',
                            anchor: 'start',
                            fill: CHART_COLORS.muted,
                            fontSize: 11,
                          }),
                        ]
                      : [
                          text(nodes, {
                            id: 'names',
                            x: (n) => n.x1 + 6,
                            y: 'y',
                            text: (n) =>
                              `${n.data.label} ${compactDollars(n.value)}`,
                            key: 'key',
                            anchor: 'start',
                            fill: CHART_COLORS.foreground,
                            fontSize: 11,
                            fontWeight: 600,
                          }),
                        ]),
                  ]
                },
              }),
            ],
            scales: { x: null, y: null },
            color: {
              domain: Object.keys(COLOR) as Array<FlowKind>,
              range: Object.values(COLOR),
            },
            margin: 0,
          }
        },
        {
          // No focus dot on a stream or bar; the tooltip names what's in view.
          focusRing: false,
          tooltip: {
            use: tooltip,
            content: (points) => {
              const d = points[0]?.datum as
                | {
                    kind: 'link'
                    value: number
                    sourceNode: { data: MoneyNode }
                    targetNode: { data: MoneyNode }
                  }
                | { kind: 'node'; value: number; data: MoneyNode }
                | undefined
              if (!d) return { rows: [] }
              return d.kind === 'link'
                ? {
                    title: `${d.sourceNode.data.label} → ${d.targetNode.data.label}`,
                    rows: [
                      {
                        label: 'Amount',
                        value: dollars(d.value),
                        color: COLOR[d.targetNode.data.kind],
                      },
                    ],
                  }
                : {
                    title: d.data.label,
                    rows: [
                      {
                        label: 'Amount',
                        value: dollars(d.value),
                        color: COLOR[d.data.kind],
                      },
                    ],
                  }
            },
          },
        },
      ),
    [flows],
  )

  return (
    <ChartCard
      headline={
        takeHome !== null && (
          <>
            Take-home{' '}
            <span className="font-semibold text-foreground">
              {dollars(takeHome)}
            </span>
          </>
        )
      }
      footer={
        <span className="flex flex-wrap gap-x-3 gap-y-1">
          {TAGS.map((tag) => (
            <span key={tag} className="inline-flex items-center gap-1">
              <LegendSwatch color={TAG_FILL[tag]} shape="dot" />
              {TAG_LABELS[tag]}
            </span>
          ))}
        </span>
      }
    >
      {flows.full.nodes.length ? (
        <Chart
          definition={definition}
          height={HEIGHT}
          initialWidth={360}
          ariaLabel={flowSummary(flows.full.nodes)}
        />
      ) : (
        <p className="py-6 text-center text-sm text-muted">
          Nothing spent yet.
        </p>
      )}
    </ChartCard>
  )
}
