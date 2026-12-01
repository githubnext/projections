/**
 * A tone: how much an item asks for attention, independent of its change. `quiet` is a lesser item (one that only
 * reads, a value known only in part), its text muted; `flag` is a domain flag that isn't a change (a write, a
 * privileged permission), its text in the full foreground at semibold weight. Neither uses a change hue, a dashed edge
 * or opacity, so a tone never reads as added, removed or modified, and an item's change marking still wins over it.
 */
export type Tone = 'default' | 'quiet' | 'flag'

/** The tones, in order of attention. */
export const tones: readonly Tone[] = ['quiet', 'default', 'flag']

/**
 * The attribute that carries a tone (`data-projections-tone`), for any element (HTML or SVG text). Spread it; the
 * default tone adds nothing. The kit's styles color and weight the element by it.
 */
export function toneAttributes(tone: Tone | undefined): {'data-projections-tone'?: Exclude<Tone, 'default'>} {
  return tone && tone !== 'default' ? {'data-projections-tone': tone} : {}
}
