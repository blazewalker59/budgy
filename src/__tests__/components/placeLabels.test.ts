import { expect, it } from 'vitest'
import { placeLabels } from '@/components/charts/FlowChart'

const gaps = (places: ReturnType<typeof placeLabels>) => {
  const ys = places.map((p) => p.y).sort((a, b) => a - b)
  return ys.slice(1).map((y, i) => y - ys[i])
}

it('keeps names apart where thin bars crowd, inside the chart', () => {
  const crowded = [10, 300, 306, 311, 318].map((y, i) => ({
    key: `${i}`,
    x: 0,
    y,
  }))
  const placed = placeLabels(crowded, 320, 27)
  expect(Math.min(...gaps(placed))).toBeGreaterThanOrEqual(27)
  for (const p of placed) {
    expect(p.y).toBeGreaterThanOrEqual(13.5)
    expect(p.y).toBeLessThanOrEqual(320 - 13.5)
  }
})

it('leaves names by their bars when there is room', () => {
  const roomy = [40, 120, 200].map((y, i) => ({ key: `${i}`, x: 0, y }))
  expect(placeLabels(roomy, 320, 27).map((p) => p.y)).toEqual([40, 120, 200])
})
