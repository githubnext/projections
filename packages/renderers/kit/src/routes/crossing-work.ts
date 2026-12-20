// How much work crossing tests do: each routing run counts its own on a meter, which its polish budgets read
// (`passPolishSamples`); the kit's performance budgets (`test/performance.test.mjs`) read every run's added up. Not
// exported.

/**
 * Crossing work done: samples of route pairs whose bounds met, so their segments were tested (both routes' samples,
 * once per pair tested); segment pairs whose bounds met, so their sides were compared; and points tested against
 * ignored ones.
 */
export interface CrossingMeter {
  walked: number
  compared: number
  proximity: number
}

/** A meter at zero. */
export const crossingMeter = (): CrossingMeter => ({walked: 0, compared: 0, proximity: 0})

/** Every routing run's crossing work added up (`addCrossingWork`), for the performance tests; routing never reads it. */
export const crossingWork: CrossingMeter = crossingMeter()

/** Adds a finished run's crossing work to `crossingWork`. */
export function addCrossingWork(work: CrossingMeter): void {
  crossingWork.walked += work.walked
  crossingWork.compared += work.compared
  crossingWork.proximity += work.proximity
}

/** Where crossing tests no one measures count their work (a public utility called outside routing): never read. */
export const unmetered: CrossingMeter = crossingMeter()
