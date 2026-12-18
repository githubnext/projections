// How many routing passes ran to the end and how many stopped early, and which passes spent their polish budget, for
// the kit's performance budgets (`test/performance.test.mjs`); not exported.

/**
 * Routing passes that routed every relationship, and those that stopped once the gap had to grow anyway; by pass, how
 * many times one spent its polish budget (`Pass.budget`) and left the rest of its routes as they were; and the routes
 * searched for round the boundaries on the grid (see `boundaryRoute`).
 */
export const routingWork = {
  routed: 0,
  stopped: 0,
  exhausted: {ports: 0, build: 0, separate: 0, untangle: 0, corridors: 0, trunks: 0, unhide: 0},
  boundaryRoutes: 0,
}
