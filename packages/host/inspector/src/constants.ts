// The Inspector's constants: named limits, timings, abbreviations and protocol values
// (docs/maintainers/linting.md#rules-of-our-own), shared ones first, then grouped by the module that uses them.

/** Milliseconds in a second, seconds in a minute and in an hour, for durations said in words. */
export const msPerSecond = 1000
export const secondsPerMinute = 60
export const secondsPerHour = 3600
/** Bytes in a mebibyte, for sizes said in MiB. */
export const bytesPerMib = 1024 * 1024

/** How many hex digits of a commit the Inspector shows, as a revision's short name. */
export const shortCommit = 8
/** A digest as the Inspector shows it: `sha256:` and the first twelve hex digits of the hash. */
export const shortDigest = 19
/** An ISO 8601 date's length, `YYYY-MM-DD`: the date part of a timestamp. */
export const isoDateLength = 10

/** HTTP's "Not Found": a route or a revision the runner doesn't have. */
export const httpNotFound = 404
/** HTTP's "Request Timeout": the runner gave up on a request it may answer when asked again. */
export const httpRequestTimeout = 408
/** HTTP's success statuses: 200 and up, below 300. */
export const httpSuccess = {from: 200, below: 300}

/** The longest custom renderer base URL the runner may report. */
export const maxCustomRendererBase = 1024
/** The longest reason a runner gives for not serving a custom renderer (`customRendererWithheld`), in characters. */
export const maxWithheldReason = 2000
/** The longest account a runner gives of where a custom renderer comes from (`customRendererOrigin`), in characters. */
export const maxRendererOrigin = 2000
/** How many recent revisions the Inspector asks the runner for, for its revision pickers. */
export const recentRevisions = 30

// app/activity.tsx

/** How soon after an extraction starts, ms, a live change still counts as what started it. */
export const replayStartSlackMs = 50

// app/cards.tsx, parts/save.tsx

/** How long, ms, a copy button says it copied, on a card and in the save menu. */
export const copiedCardMs = 1500
export const copiedSaveMs = 2000
/** How many diagnostics a failure card lists; the rest are counted, and are in the Diagnostics panel. */
export const failureDiagnosticsListed = 8

// app/extraction-coordinator.ts, app/extraction-state.ts

/** How many extraction jobs keep their raw output available, the oldest dropped first. */
export const keptJobs = 20
/** How often, ms, a running extraction job is polled. */
export const extractionPollMs = 200
/** How many extractions are kept to present again (`extracted`), across projections, revisions and definitions. */
export const maxExtracted = 24

// app/handle-summary.ts

/** How many rows a summary describes, changed ones first. */
export const summaryRows = 100

// app/part-options.ts

/** The most `data` fields the default comparator's ordering offers. */
export const orderingDataFields = 12

// app/persistence.ts

/** How many recent pairs of revisions are remembered. */
export const recentPairs = 5

// app/use-live-changes.ts

/** Within this many ms of the last replay, a renderer change is the same replay. */
export const replayWindowMs = 1000
/** How long, ms, the Inspector waits before watching the runner's changes again after the watch failed. */
export const watchRetryMs = 2000

// app/use-artifacts.ts, client/comparator.ts

/** Largest comparator file the Inspector accepts. */
export const maxComparatorBytes = 16 * bytesPerMib
/** Base64 writes every 3 bytes as 4 characters. */
export const base64Group = {bytes: 3, chars: 4}

// client/create.ts

/** The most revisions the runner lists in one request. */
export const maxRevisionsLimit = 100

// client/guards.ts

/** The longest renderer development server URL the runner may report. */
export const maxDevServerUrl = 200

// client/renderers.ts

/** The most renderers the runner may list. */
export const maxRenderers = 100

// notices.ts

/** At most this many missing inputs are named in a notice. */
export const noticeNamed = 5

// shell/title-bar.tsx

/** How often, ms, the status line's relative times move on. */
export const clockMs = 5000
/** For this many seconds after an update, the title bar says it was just now. */
export const justNowSeconds = 5

// snapshot/marker.ts

/** How long the page must stay unchanged after every pane has painted, ms. */
export const quiet = 250

// snapshot/playback-settings.ts

/** The longest a snapshot's turn frame may be, ms. */
export const maxTurnFrameMs = 1000

// snapshot/playback.ts

/** The longest name a recording may give a playback step, characters. */
export const maxPlaybackStepLength = 64

// sweep/grid.tsx

/** How many changes the sweep grid shows by default, and at most. */
export const sweepLastDefault = 20
export const sweepLastMax = 100
/** How long, ms, the pointer rests on a sweep cell before its tooltip opens. */
export const sweepTooltipDelayMs = 250

// sweep/poll.ts

/** Delay in ms before polling a running sweep again after a response. */
export const sweepPollMs = 1000

// sweep/stats.ts

/** Below this many swept changes, a projection's signal isn't judged (`JUDGED_FROM` in the CLI's sweep/constants.rs). */
export const judgedFrom = 4
/** How much a bot change counts when ranking, as a share of another change (`BOT_SHARE` in the CLI's sweep/constants.rs). */
export const botWeight = 1 / 4
/** A projection that changes on this share of its changes or more is noisy (`NOISY_FROM` in the CLI's sweep/constants.rs). */
export const noisyFrom = 0.8
/** A projection that changes on this share of its changes or fewer is rare (`RARE_UP_TO` in the CLI's sweep/constants.rs). */
export const rareUpTo = 0.25
/** Where each signal ranks a projection in the sweep, structural ones first; skipped projections rank after every one. */
export const signalRank = {rare: 0, steady: 1, unknown: 2, partial: 3, noisy: 4, quiet: 5, failed: 6} as const
export const skippedRank = 7

// sweep/thumbnails.tsx

/**
 * Requests for one thumbnail, when they time out: the runner finishes a render that outlasts a request (a first one
 * starts a cold browser) and keeps it for the next.
 */
export const thumbnailAttempts = 3

// transport/errors.ts

/** The most characters of a runner's plain-text refusal an error quotes. */
export const refusalQuoted = 300

// transport/message-transport.ts, transport/messages.ts

/** The most characters of a path that isn't an Inspector API path an error quotes. */
export const badPathQuoted = 200
/** The longest Inspector API path a message may carry. */
export const maxApiPath = 4096

// viewer/chrome.tsx

/** How many hex digits of a commit the viewer's title shows: Git's default abbreviation. */
export const titleShortCommit = 7

// viewer/lifecycle.ts

/** How long, ms, a stopped viewer page waits before it asks again. */
export const retryMs = 2000

// viewer/mount.tsx

/** How often, ms, the viewer page refreshes what it reports and shows. */
export const viewerRefreshMs = 400

// viewer/page.ts

/** How many random bytes a viewer page's ID has, and the base they are written in. */
export const pageIdBytes = 16
export const hexRadix = 16

// A pull request artifact's loading indicator (export/loading.ts).
/** How long the indicator fades out over the drawing, once the renderer has drawn: the CLI's `LOADING_FADE`. */
export const loadingFadeMs = 180

// An exported page's load hold (export/load-hold.ts).
/** The longest an exported page holds its `load` event while the view starts: past this it fires, drawn or not. */
export const loadHoldMs = 30_000
