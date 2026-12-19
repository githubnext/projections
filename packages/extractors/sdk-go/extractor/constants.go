package extractor

import "regexp"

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

// maxFailureCauses is how many errors deep a failure's summary follows an error's Unwrap() error for its type.
const maxFailureCauses = 16

// genericErrors are the types of Go's own errors and wrappers ([errors.New], [fmt.Errorf], [errors.Join]), which a
// failure's summary looks past for an error's type.
var genericErrors = []string{"*errors.errorString", "*fmt.wrapError", "*fmt.wrapErrors", "*errors.joinError"}

// typeName is an error's type as a failure's summary may say it: a name, never text.
var typeName = regexp.MustCompile(`^[*\[\]A-Za-z0-9_./]{1,128}$`)
