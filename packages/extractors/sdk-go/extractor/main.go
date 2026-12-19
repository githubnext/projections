package extractor

import (
	"errors"
	"fmt"
	"io"
	"os"
	"os/exec"
	"reflect"
	"slices"
	"strings"
	"unicode"
)

// Main runs an extractor: it reads the request on stdin, calls extract, adds what the subject checks found and the
// warnings it reported ([Request.Finish]) and writes the extraction to stdout. When any of it fails it writes the
// failure report to stdout, so the runner names the failure rather than a line of stderr: the one extract returned
// ([Fail]), else one whose summary is the error's own message. Then it writes "error: " and the message to stderr, the
// run's log, and exits with status 1. Call it from your main function:
//
//	func main() { extractor.Main(extract) }
func Main(extract func(*Request) (Extraction, error)) {
	MainWith(SummariesSDK, extract)
}

// MainWith is [Main], its failure's summary as summaries says: [SummariesMessages] shares the error's message, which
// you then keep free of a program's output and secrets.
func MainWith(summaries Summaries, extract func(*Request) (Extraction, error)) {
	request, err := run(extract)
	if err != nil {
		reportFailure(os.Stdout, err, request, summaries)
		fmt.Fprintf(os.Stderr, "error: %v\n", err)
		os.Exit(1)
	}
}

// reportFailure writes err's failure report, its summary as summaries says, to stdout, unless stdout already holds its
// one document: an extraction [Result] wrote, after which a failure is the log's alone.
func reportFailure(stdout io.Writer, err error, request *Request, summaries Summaries) {
	resultOnce.Lock()
	defer resultOnce.Unlock()
	if resultWritten {
		return
	}
	_, _ = stdout.Write(FailureReport(failedWith(err, summaries), request))
	resultWritten = true
}

// bounded is text when it has at most maxSummaryChars characters, else at most that many of them followed by an
// ellipsis, as the Rust SDK cuts a summary. A cut inside a word keeps none of that word: a URL cut before its @host
// would keep credentials no redaction can recognise.
func bounded(text string) string {
	// Byte offsets: of the character after the first maxSummaryChars, and of the last space up to and including it.
	cut, space, count := -1, 0, 0
	for offset, character := range text {
		if unicode.IsSpace(character) {
			space = offset
		}
		if count == maxSummaryChars {
			cut = offset
			break
		}
		count++
	}
	if cut < 0 {
		return text
	}
	return strings.TrimRightFunc(text[:space], unicode.IsSpace) + "…"
}

// held is the first error in err's tree (as errors.As walks it, through Unwrap() error and Unwrap() []error) that
// matches, searching at most maxHeldErrors errors, and whether the search finished: past that, one may be held unseen.
// errors.As stops at the first of a type, a typed nil among them, so one after it, in errors.Join say, would go unseen.
func held(err error, matches func(error) bool) (error, bool) {
	pending := []error{err}
	for searched := 0; len(pending) > 0; searched++ {
		if searched == maxHeldErrors {
			return nil, false
		}
		at := pending[0]
		pending = pending[1:]
		if at == nil {
			continue
		}
		if matches(at) {
			return at, true
		}
		switch tree := at.(type) {
		case interface{ Unwrap() error }:
			pending = append(pending, tree.Unwrap())
		case interface{ Unwrap() []error }:
			pending = append(pending, tree.Unwrap()...)
		}
	}
	return nil, true
}

// isFailed is whether err is a [Failed] that isn't a typed nil.
func isFailed(err error) bool {
	failed, ok := err.(*Failed)
	return ok && failed != nil
}

// isProgram is whether err is a program's failure as os/exec reports it: one that exited ([exec.ExitError]) or never
// started ([exec.Error]).
func isProgram(err error) bool {
	switch program := err.(type) {
	case *exec.ExitError:
		return program != nil
	case *exec.Error:
		return program != nil
	}
	return false
}

// typeOf is the type err is, as a summary may say it (`*fs.PathError`): the first in its chain of Unwrap() error that
// isn't one of Go's own wrappers ([errors.New]'s, [fmt.Errorf]'s, [errors.Join]'s), or "" when none is.
func typeOf(err error) string {
	for depth := 0; err != nil && depth < maxFailureCauses; depth++ {
		name := reflect.TypeOf(err).String()
		if !slices.Contains(genericErrors, name) {
			if typeName.MatchString(name) {
				return name
			}
			return ""
		}
		wrapper, ok := err.(interface{ Unwrap() error })
		if !ok {
			return ""
		}
		err = wrapper.Unwrap()
	}
	return ""
}

// failedOf is the failure err reports, only in the SDK's words (.decisions/0034-failure-summaries-are-the-sdks-words.md):
// the [Failed] it wraps; else, for an error holding a program that failed, how it ended; else that the extractor failed,
// with err's type ([typeOf]). Never a message: one could repeat what a program was given or wrote, or a secret, and the
// summary is shared beyond the run's log, which keeps the whole error. Report a reason you want shared with [Fail].
func failedOf(err error) *Failed {
	return failedWith(err, SummariesSDK)
}

// failedWith is [failedOf], or with [SummariesMessages], the [Failed] err wraps, else how a program it holds ended,
// else err's message (its %w chain included, as Go writes it), cut as [bounded] cuts it, or the shared words for one
// that says nothing.
func failedWith(err error, summaries Summaries) (failed *Failed) {
	defer func() {
		if recover() != nil {
			failed = &Failed{Summary: messageExtractorFailed}
		}
	}()
	// As errors.As finds it, depth first and through As methods; else past a typed nil, which stops errors.As.
	var reported *Failed
	if errors.As(err, &reported) && reported != nil {
		return reported
	}
	if found, _ := held(err, isFailed); found != nil {
		return found.(*Failed)
	}
	program, _ := held(err, isProgram)
	if summaries == SummariesMessages {
		return &Failed{Summary: messagesOf(err, program)}
	}
	if program != nil {
		return &Failed{Summary: ended(program)}
	}
	if kind := typeOf(err); kind != "" {
		return &Failed{Summary: messageExtractorFailed + " with " + kind}
	}
	return &Failed{Summary: messageExtractorFailed}
}

// messagesOf is err's summary with [SummariesMessages]: each error's own words along its chain of Unwrap() error,
// outermost first, then how program, the failed program err holds, ended, never its own message; when the chain
// doesn't reach program, how it ended alone; when err holds none, its message.
func messagesOf(err error, program error) string {
	if program == nil {
		if said := strings.TrimSpace(err.Error()); said != "" {
			return bounded(said)
		}
		return messageExtractorFailed
	}
	var said []string
	for depth := 0; err != nil && depth < maxFailureCauses; depth++ {
		if err == program {
			return bounded(strings.Join(append(said, ended(program)), ": "))
		}
		message := strings.TrimSpace(err.Error())
		wrapper, ok := err.(interface{ Unwrap() error })
		var next error
		if ok {
			next = wrapper.Unwrap()
		}
		if next != nil {
			message = strings.TrimSpace(strings.TrimSuffix(message, ": "+next.Error()))
		}
		if message != "" && !slices.Contains(said, message) {
			said = append(said, message)
		}
		if !ok {
			break
		}
		err = next
	}
	return ended(program)
}

// ended is how program, an error [isProgram] holds, ended.
func ended(program error) string {
	exited, ok := program.(*exec.ExitError)
	if !ok {
		return commandFailed
	}
	if code := exited.ExitCode(); code >= 0 {
		return fmt.Sprintf(commandExited, code)
	}
	return commandStopped
}

func run(extract func(*Request) (Extraction, error)) (*Request, error) {
	request, err := ReadRequest(os.Stdin)
	if err != nil {
		return nil, err
	}
	extraction, err := extract(request)
	if err != nil {
		return request, err
	}
	if extraction, err = request.Finish(extraction); err != nil {
		return request, err
	}
	_, err = Result(extraction)
	return request, err
}
