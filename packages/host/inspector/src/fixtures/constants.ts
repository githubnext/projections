/** How long the check probe waits for the renderer document to answer a measurement before the check is inconclusive. */
export const PROBE_ANSWER_MS = 10_000

/**
 * How long a renderer's frame may be laid out at a height its document doesn't have before the stage shows it again,
 * ms (see `frameStallMachine` in frame-stall.ts). A busy machine delivers a resize within this; Chrome sometimes never
 * does.
 */
export const FRAME_STALL_MS = 3000

/** How long the stage keeps a frame hidden, once the page has rendered it hidden, before showing it again, ms. */
export const FRAME_HIDDEN_MS = 200

/** How many random bytes the channel a stage gives its frames has (`Stage.channel`), as the host's own nonces have. */
export const STAGE_CHANNEL_BYTES = 24
