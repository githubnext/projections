package extractor

// maxSummaryChars is the most characters a summary of an error the extractor returns keeps, as the Rust SDK's: a
// reason is one line someone reads, and the failure report stays well inside the runner's bound.
const maxSummaryChars = 1000

// maxHeldErrors is how many errors a failure's summary searches an error's tree for a failure or a failed program.
const maxHeldErrors = 256

// commandExited is the summary of an error holding a program that exited with a status other than 0, with that status:
// Go's exit error doesn't name the program, and any other message in the error could repeat what it was given or wrote.
const commandExited = "A command exited with exit code %d"

// commandStopped is the summary of an error holding a program a signal stopped.
const commandStopped = "A command was stopped by a signal"

// commandFailed is the summary of an error holding a program that never started.
const commandFailed = "A command failed"

// fileOrCommandFailed is the summary of an error naming a path, which may be a command, before the operating system's
// words for what went wrong.
const fileOrCommandFailed = "A file or command failed"

// operationCancelled is the summary of an error holding a cancelled context, a command's among them.
const operationCancelled = "A command or operation was cancelled"

// operationTimedOut is the summary of an error holding a context past its deadline, a command's among them.
const operationTimedOut = "A command or operation timed out"
