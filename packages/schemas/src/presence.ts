// Whether what a projection describes exists at each side of a pair, and what the change did to it: the TypeScript
// mirror of the engine's `presence` module (packages/engine/src/presence.rs), for callers that can't wait on the
// engine, such as a renderer's first paint. The shared conformance corpus (fixtures/conformance.json, its `presence`
// cases) holds both to the same answers; prefer `ProjectionEngine.presence` where it's at hand.
import type {Extraction} from './index.js'

/** What is known of one extraction's subject: reported, inferred or `unknown`. */
export type SidePresence = 'present' | 'absent' | 'unknown'

/**
 * What a pair's subject did: `added` (absent before, present after), `removed` (present before, absent after),
 * `absent` (on both sides), `present` (on both sides), or `unknown` when either side's presence is.
 */
export type PresenceTransition = 'added' | 'removed' | 'absent' | 'present' | 'unknown'

/** One extraction's presence, and whether it was inferred rather than reported. */
export interface ExtractionPresence {
  presence: SidePresence
  inferred: boolean
}

/**
 * A pair's presence (`ProjectionEngine.presence`, `presenceChange`): each side's and what the change did to the
 * subject. `inferred` is true when either side's presence was inferred rather than reported.
 */
export interface PresenceChange {
  before: SidePresence
  after: SidePresence
  change: PresenceTransition
  inferred: boolean
}

/** What presence reads of an extraction: a whole `Extraction` will do. */
export type PresenceSide = Partial<Pick<Extraction, 'presence' | 'missingInputs' | 'entities' | 'relationships'>>

/**
 * One extraction's presence. A reported `presence` is taken as written. Omitted, it isn't reported, which is unknown,
 * never present; it is inferred `present` when the extraction has items (an absent one can't), and `absent` when it
 * has none and names missing inputs (the legacy reading, which v1 removes by requiring `presence`).
 */
export function extractionPresence(extraction: PresenceSide): ExtractionPresence {
  const {presence} = extraction
  if (presence === 'present' || presence === 'absent') return {presence, inferred: false}
  if ((extraction.entities?.length ?? 0) > 0 || (extraction.relationships?.length ?? 0) > 0) return {presence: 'present', inferred: true}
  if ((extraction.missingInputs?.length ?? 0) > 0) return {presence: 'absent', inferred: true}
  return {presence: 'unknown', inferred: false}
}

/** What a change did to its subject, by its presence before and after (`before/after`); any pair with an unknown side is unknown. */
const presenceTransitions = new Map<string, PresenceTransition>([
  ['absent/present', 'added'],
  ['present/absent', 'removed'],
  ['absent/absent', 'absent'],
  ['present/present', 'present'],
])

/** What the change between `before` and `after` did to their subject, from each side's `extractionPresence`. */
export function presenceChange(before: PresenceSide, after: PresenceSide): PresenceChange {
  const [first, second] = [extractionPresence(before), extractionPresence(after)]
  const pair = `${first.presence}/${second.presence}`
  const change = presenceTransitions.get(pair) ?? 'unknown'
  return {before: first.presence, after: second.presence, change, inferred: first.inferred || second.inferred}
}
