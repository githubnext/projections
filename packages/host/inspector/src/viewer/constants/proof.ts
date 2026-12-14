// The viewer page's proof check (`viewer/proof.ts`).

/** How many random bytes a challenge has: 128 bits, so a proof can't be fetched ahead for it. */
export const challengeBytes = 16

/** Hexadecimal, as challenges and proofs are written. */
export const hexRadix = 16

/** The status a request the page didn't send has, as `InspectorRequestError` takes it: no server answered as the viewer. */
export const notProven = 0
