/** A rectangle for one item, in the same units as the area it fills. */
export interface Tile {
  id: string
  x: number
  y: number
  w: number
  h: number
}

/** The worst (largest) aspect ratio in a row of areas laid along `side`. */
function worst(row: readonly number[], side: number): number {
  const sum = row.reduce((s, a) => s + a, 0)
  if (sum <= 0 || side <= 0) return Number.POSITIVE_INFINITY
  let max = 0
  let min = Number.POSITIVE_INFINITY
  for (const a of row) {
    max = Math.max(max, a)
    min = Math.min(min, a)
  }
  const s2 = side * side
  const sum2 = sum * sum
  return Math.max((s2 * max) / sum2, sum2 / (s2 * min))
}

/**
 * Squarified treemap (Bruls, Huizing and van Wijk): tiles whose areas follow
 * `value`, as close to squares as the greedy method gets. Items with no
 * positive value get no tile. Biggest first, starting at the top left.
 */
export function squarify(
  items: readonly { id: string; value: number }[],
  width: number,
  height: number,
): Tile[] {
  const sorted = items.filter((i) => i.value > 0).sort((a, b) => b.value - a.value)
  const total = sorted.reduce((s, i) => s + i.value, 0)
  if (total <= 0 || width <= 0 || height <= 0) return []
  const scale = (width * height) / total
  const areas = sorted.map((i) => i.value * scale)
  const out: Tile[] = []
  let x = 0
  let y = 0
  let w = width
  let h = height
  let start = 0
  while (start < areas.length) {
    const side = Math.min(w, h)
    let end = start + 1
    while (
      end < areas.length &&
      worst(areas.slice(start, end + 1), side) <= worst(areas.slice(start, end), side)
    ) {
      end++
    }
    const row = areas.slice(start, end)
    const sum = row.reduce((s, a) => s + a, 0)
    if (w >= h) {
      // Lay the row as a column on the left.
      const colW = sum / h
      let cy = y
      row.forEach((a, k) => {
        const th = a / colW
        out.push({ id: sorted[start + k]?.id ?? '', x, y: cy, w: colW, h: th })
        cy += th
      })
      x += colW
      w -= colW
    } else {
      // Lay the row along the top.
      const rowH = sum / w
      let cx = x
      row.forEach((a, k) => {
        const tw = a / rowH
        out.push({ id: sorted[start + k]?.id ?? '', x: cx, y, w: tw, h: rowH })
        cx += tw
      })
      y += rowH
      h -= rowH
    }
    start = end
  }
  return out
}
