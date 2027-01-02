// What a comparison pair keeps showing of its sides while another pair computes.

/** What a pair holds of the outcome it shows: the outcome, and everything its sides said then (`said`). */
export interface Held<Outcome> {
  outcome: Outcome
  said: string
}

/**
 * Whether a pair refreshes what it holds: once an outcome settles, whenever it or what its sides say (`said`, each
 * label and each fact) changed since, so a host that words a side anew while the outcome stays is held as it is now
 * and a pair that computes afterwards keeps showing the newest; never while a pair computes.
 */
export function refreshesHeld<Outcome>(held: Held<Outcome> | undefined, outcome: Outcome, computing: boolean, said: string): boolean {
  if (computing) return false
  else return held?.outcome !== outcome || held.said !== said
}
