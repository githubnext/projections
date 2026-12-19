package extractor

// maxSummaryChars is the most characters a summary of an error the extractor returns keeps, as the Rust SDK's: a
// reason is one line someone reads, and the failure report stays well inside the runner's bound.
const maxSummaryChars = 1000
