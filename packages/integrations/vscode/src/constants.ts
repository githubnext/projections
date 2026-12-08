// The VS Code extension's numbers, each named once: the backend's HTTP statuses it acts on, and how often and how much
// it asks the backend for.

/** The backend answered the request. */
export const statusOk = 200
/** The backend accepted a job or run, which goes on after it answers (`POST /api/jobs`, `POST /api/sweep`). */
export const statusAccepted = 202

/** How long a comparison job's poll waits between asking for its state, in milliseconds. */
export const jobPollMs = 300

/** The most projections a recent-commits run checks, which keeps it bounded in a repository with many. */
export const recentProjectionsLimit = 50
/** How many of the latest commits a recent-commits run checks. */
export const recentCommitsChecked = 10
/** How long a recent-commits run's poll waits between asking for its progress, in milliseconds. */
export const recentPollMs = 500
/** How much of a refused start's body the error quotes, in characters. */
export const refusalExcerptLength = 300
