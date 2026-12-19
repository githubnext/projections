package extractor

import (
	"fmt"
	"io"
	"os"
	"os/exec"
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

// held is the first error of type T in err's tree (as errors.As walks it, through Unwrap() error and Unwrap() []error)
// that isn't a typed nil, searching at most maxHeldErrors errors. errors.As stops at the first of type T, a typed nil
// among them, so one after it, in errors.Join say, would go unseen.
func held[T comparable](err error) (T, bool) {
	var none T
	pending := []error{err}
	for searched := 0; len(pending) > 0 && searched < maxHeldErrors; searched++ {
		at := pending[0]
		pending = pending[1:]
		if at == nil {
			continue
		}
		if found, ok := at.(T); ok && found != none {
			return found, true
		}
		switch tree := at.(type) {
		case interface{ Unwrap() error }:
			pending = append(pending, tree.Unwrap())
		case interface{ Unwrap() []error }:
			pending = append(pending, tree.Unwrap()...)
		}
	}
	return none, false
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
	if found, ok := held[*Failed](err); ok {
		return found
	}
	if exited, ok := held[*exec.ExitError](err); ok {
		if code := exited.ExitCode(); code >= 0 {
			return &Failed{Summary: fmt.Sprintf(commandExited, code)}
		}
		return &Failed{Summary: commandStopped}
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
