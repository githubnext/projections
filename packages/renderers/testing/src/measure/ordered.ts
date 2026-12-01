// What an entity element paints, collected per part: in a list in the union's order, its items read canonically.

/** A mark sized by a shared scale (`data-projections-scale`): its scale's name and its size, width and height. */
export interface ScaledMark {
  scale: string
  size: [number, number]
}

/** Where a part's paint, text and scaled marks go as `paintOf` reads it. */
export interface Sink {
  paint: string[]
  text: string[]
  scaled: ScaledMark[]
}

/**
 * Appends a list's items (`data-projections-order`) in a canonical order, by their text and then their paint, so the
 * same items read the same whichever revision's order they stand in.
 */
export function appendCanonically(into: Sink, items: readonly Sink[]): void {
  const order = (item: Sink) => `${item.text.join(' ')}\u0000${item.paint.join(';')}`
  for (const item of items.toSorted((a, b) => (order(a) < order(b) ? -1 : order(a) > order(b) ? 1 : 0))) {
    into.paint.push(...item.paint)
    into.text.push(...item.text)
    into.scaled.push(...item.scaled)
  }
}
