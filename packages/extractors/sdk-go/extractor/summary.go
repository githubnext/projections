package extractor

// A failure's summary (.decisions/0034-failure-summaries-are-the-sdks-words.md): what Run reports of an error extract
// returns.

import (
	"fmt"
	"os/exec"
	"reflect"
	"slices"
	"strings"
	"unicode"
)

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
func failedWith(err error, summaries Summaries) *Failed {
	failed, _ := summarized(err, summaries)
	return failed
}

// summarized is [failedWith] and, when its summary is all in the SDK's own words, those words as the SDKs' messages,
// in order (.decisions/0119-producer-words-are-a-catalog-beside-it.md): none for a [Failed] err wraps, which is the
// extractor's own, or with [SummariesMessages].
func summarized(err error, summaries Summaries) (failed *Failed, words []message) {
	defer func() {
		if recover() == nil {
			return
		}
		failed, words = &Failed{Summary: messageExtractorFailed}, nil
		// Shared messages have no words, whatever the summary says.
		if summaries == SummariesSDK {
			words = wordsOf(said(wordsExtractorFailed, nil))
		}
	}()
	if reported := failureIn(err); reported != nil {
		return reported, nil
	}
	program, _ := held(err, isProgram)
	if summaries == SummariesMessages {
		return &Failed{Summary: led(program, messagesOf(err, program))}, nil
	}
	if program != nil {
		summary := ended(program)
		return &Failed{Summary: led(program, summary)}, ledWords(program, summary, endedWords(program))
	}
	if kind := typeOf(err); kind != "" {
		return &Failed{Summary: messageExtractorFailed + " with " + kind}, wordsOf(said(wordsExtractorFailedWithType, map[string]any{"type": kind}))
	}
	return &Failed{Summary: messageExtractorFailed}, wordsOf(said(wordsExtractorFailed, nil))
}

// led is summary led by the purpose of program, a tool [Request.Run] ran, when it has one: the author's words for what
// the extractor was doing, cut as [bounded] cuts a summary.
func led(program error, summary string) string {
	text, purpose := purposed(program, summary)
	if purpose == "" {
		return summary
	}
	return bounded(text)
}

// purposed is summary led by the purpose of program, a tool [Request.Run] ran, uncut, and that purpose; summary and ""
// when it has none.
func purposed(program error, summary string) (text, purpose string) {
	ran, ok := program.(*ToolError)
	if !ok || oneLine(ran.Purpose) == "" {
		return summary, ""
	}
	purpose = oneLine(ran.Purpose)
	return purpose + " failed: " + summary, purpose
}

// ended is how program, an error [isProgram] holds, ended: for a tool [Request.Run] ran, which tool and how.
func ended(program error) string {
	if ran, ok := program.(*ToolError); ok {
		return ran.Summary()
	}
	exited, ok := program.(*exec.ExitError)
	if !ok {
		return commandFailed
	}
	if code := exited.ExitCode(); code >= 0 {
		return fmt.Sprintf(commandExited, code)
	}
	return commandStopped + stoppedBy(exited.ProcessState)
}
