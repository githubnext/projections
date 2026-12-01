// What an entity element paints across revisions: a mark sized by a shared scale reads its size by scale, and a list in
// the union's order reads its items canonically, so the endpoint checks compare one revision with the comparison.

/**
 * A mark sized by a shared scale (`data-projections-scale`): its scale's name, its box's size (width and height) and
 * the lengths its paint draws its value with (a gradient's stops, a ring's dash), in order.
 */
export interface ScaledMark {
  scale: string
  size: [number, number]
  lengths: number[]
}

/** Where a part's paint, text and scaled marks go as `paintOf` reads it. */
export interface Sink {
  paint: string[]
  text: string[]
  scaled: ScaledMark[]
}

/** The properties a scaled mark may draw its value in: a gradient's stops, dashes along a ring. */
const scaledProperties = new Set(['background-image', 'stroke-dasharray'])

/**
 * A scaled mark's paint value with its lengths taken out (`#`, so its colors still count) and the lengths it draws its
 * value with: every stop length of a gradient, and a dash pattern's first length (its dash; the gap is what is left
 * of the ring). Other properties are left as they are.
 */
export function scaledValue(property: string, value: string): {paint: string; lengths: number[]} {
  if (!scaledProperties.has(property)) return {paint: value, lengths: []}
  // A dash pattern's lengths may be unitless; a gradient's colors hold numbers too, so only its lengths are taken.
  const length = property === 'stroke-dasharray' ? /-?[\d.]+(?:px|%)?/gu : /-?[\d.]+(?:px|%)/gu
  const lengths = [...value.matchAll(length)].map(match => Number.parseFloat(match[0]))
  const paint = value.replaceAll(length, '#')
  return {paint, lengths: property === 'stroke-dasharray' ? lengths.slice(0, 1) : lengths}
}

const order = (item: Sink) => `${item.text.join(' ')}\u0000${item.paint.join(';')}`
/** Its scaled marks' sizes, which one factor keeps in the same order. */
const sizes = (item: Sink) => item.scaled.flatMap(mark => [...mark.size, ...mark.lengths])

function compareItems(a: Sink, b: Sink): number {
  const [x, y] = [order(a), order(b)]
  if (x !== y) return x < y ? -1 : 1
  const [p, q] = [sizes(a), sizes(b)]
  const differs = p.findIndex((size, index) => index < q.length && size !== q[index])
  return differs >= 0 ? (p[differs] ?? 0) - (q[differs] ?? 0) : p.length - q.length
}

/**
 * Appends a list's items (`data-projections-order`) in a canonical order, by their text and paint and then their
 * scaled marks' sizes, so the same items read the same whichever revision's order they stand in.
 */
export function appendCanonically(into: Sink, items: readonly Sink[]): void {
  for (const item of items.toSorted(compareItems)) {
    into.paint.push(...item.paint)
    into.text.push(...item.text)
    into.scaled.push(...item.scaled)
  }
}
