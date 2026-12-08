// The tools command line's sizes, named once.

/** Lines of a failed step's output shown with its error (`tools visual-diff`). */
export const failureTailLines = 20
/** Characters of a commit's hash shown in a progress line. */
export const shortCommitLength = 12
/** The most output, in bytes, gofmt or go vet may write before the `go` check stops reading it. */
export const goToolOutputBytes = 64 * 1024 * 1024
