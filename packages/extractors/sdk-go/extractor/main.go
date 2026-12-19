package extractor

import (
	"context"
	"errors"
	"fmt"
	"io"
	"io/fs"
	"os"
	"os/exec"
	"strings"
	"syscall"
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
	request, err := run(extract)
	if err != nil {
		reportFailure(os.Stdout, err, request)
		fmt.Fprintf(os.Stderr, "error: %v\n", err)
		os.Exit(1)
	}
}

// reportFailure writes err's failure report to stdout, unless stdout already holds its one document: an extraction
// [Result] wrote, after which a failure is the log's alone.
func reportFailure(stdout io.Writer, err error, request *Request) {
	resultOnce.Lock()
	defer resultOnce.Unlock()
	if resultWritten {
		return
	}
	_, _ = stdout.Write(FailureReport(failedOf(err), request))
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

// mayRepeat is whether err is an error that names, or ends, a program in a way whose message, or a wrapper's, may
// repeat what the program was given or wrote: one that exited ([exec.ExitError]), never started ([exec.Error]), was
// stopped waiting for its output ([exec.ErrWaitDelay]) or cancelled or out of time ([context.Canceled],
// [context.DeadlineExceeded]), or an error naming a path ([fs.PathError]), which may be a command: os/exec gives one for
// a program it couldn't start, or the working directory it couldn't start it in.
func mayRepeat(err error) bool {
	switch named := err.(type) {
	case *exec.ExitError:
		return named != nil
	case *exec.Error:
		return named != nil
	case *fs.PathError:
		return named != nil
	}
	return err == exec.ErrWaitDelay || err == context.Canceled || err == context.DeadlineExceeded
}

// pathFailed is the summary of an error naming a path: the operating system's words for what went wrong, never the
// path, which may be a command.
func pathFailed(named *fs.PathError) string {
	var errno syscall.Errno
	if errors.As(named.Err, &errno) {
		return fileOrCommandFailed + ": " + errno.Error()
	}
	return fileOrCommandFailed
}

// failedOf is the failure err reports: the [Failed] it wraps; else, for an error holding a program that failed
// ([exec.ExitError]), only how it ended, since any other message in it could repeat what the program was given or
// wrote; else one whose summary is its message (the messages of the errors it wraps included, as Go writes them) cut as
// [bounded] cuts it, or the shared words for an error that says nothing or whose Error or As method panics.
func failedOf(err error) (failed *Failed) {
	defer func() {
		if recover() != nil {
			failed = &Failed{Summary: messageExtractorFailed}
		}
	}()
	found, complete := held(err, isFailed)
	if found != nil {
		return found.(*Failed)
	}
	program, searched := held(err, mayRepeat)
	switch ended := program.(type) {
	case *exec.ExitError:
		if code := ended.ExitCode(); code >= 0 {
			return &Failed{Summary: fmt.Sprintf(commandExited, code)}
		}
		return &Failed{Summary: commandStopped}
	case *fs.PathError:
		return &Failed{Summary: pathFailed(ended)}
	}
	switch program {
	case nil:
	case context.Canceled:
		return &Failed{Summary: operationCancelled}
	case context.DeadlineExceeded:
		return &Failed{Summary: operationTimedOut}
	default:
		return &Failed{Summary: commandFailed}
	}
	// A failed program may be held past what was searched: any message could repeat what it was given or wrote.
	if !complete || !searched {
		return &Failed{Summary: messageExtractorFailed}
	}
	summary := strings.TrimSpace(err.Error())
	if summary == "" {
		summary = messageExtractorFailed
	}
	return &Failed{Summary: bounded(summary)}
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
