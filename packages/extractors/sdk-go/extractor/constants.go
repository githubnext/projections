package extractor

import "regexp"

// maxSummaryChars is the most characters a summary of an error the extractor returns keeps, as the Rust SDK's: a
// reason is one line someone reads, and the failure report stays well inside the runner's bound.
const maxSummaryChars = 1000

// maxWords is the most messages a failure's words have, as the schemas allow one words list (maxWordsMessages).
const maxWords = 4

// maxHeldErrors is how many errors a failure's summary searches an error's tree for a failure or a failed program.
const maxHeldErrors = 256

// commandExited is the summary of an error holding a program that exited with a status other than 0, with that status:
// Go's exit error doesn't name the program, and any other message in the error could repeat what it was given or wrote.
const commandExited = "A command exited with exit code %d"

// commandStopped is the summary of an error holding a program a signal stopped, before which signal ([stoppedBy]).
const commandStopped = "A command was stopped by "

// commandFailed is the summary of an error holding a program that never started.
const commandFailed = "A command failed"

// gitPurpose is why the SDK starts Git, as the record of the programs it started says it ([NewLaunch]).
const gitPurpose = "Reading the revision with Git"

// MaxStarted is the most programs one extraction reports it started ([StartedPrograms]): the latest, as a run's log
// keeps the latest.
const MaxStarted = 100

// maxStartedFieldChars is the most characters of a start's program, purpose, directory or reason reported, so a report
// stays small.
const maxStartedFieldChars = 512

// maxFailureCauses is how many errors deep a failure's summary follows an error's Unwrap() error for its type.
const maxFailureCauses = 16

// genericErrors are the types of Go's own errors and wrappers ([errors.New], [fmt.Errorf], [errors.Join]), which a
// failure's summary looks past for an error's type.
var genericErrors = []string{"*errors.errorString", "*fmt.wrapError", "*fmt.wrapErrors", "*errors.joinError"}

// typeName is an error's type as a failure's summary may say it: a name, never text.
var typeName = regexp.MustCompile(`^[*\[\]A-Za-z0-9_./]{1,128}$`)

// Summaries is what a failure report's summary shares of an error the extractor didn't report with [Fail]
// (.decisions/0034-failure-summaries-are-the-sdks-words.md). Either way the whole error goes to stderr, the run's log
// the summary points to.
type Summaries int

const (
	// SummariesSDK, the default, shares only the SDK's words: how a program that failed ended, else the error's type.
	// Report a reason you want shared with [Fail].
	SummariesSDK Summaries = iota
	// SummariesMessages shares the error's message, a failed program still said only in the SDK's words. Choosing it
	// designates your errors' messages for output, shared beyond the run's log (a pull request comment, a CI
	// artifact): you are responsible for them holding no program's output or secret.
	SummariesMessages
)
