package extractor

// A failure's summary with [SummariesMessages]: the messages along an error's chain the extractor chose to share, each
// without what its cause or a failed tool says.

import (
	"slices"
	"strings"
	"unicode"
	"unicode/utf8"
)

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
			message = withoutRepeat(message, strings.TrimSpace(next.Error()))
		}
		message = withoutTool(message, program)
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

// separators are the marks besides white space that may separate a message's own words from its cause's message.
const separators = ":;,-"

// withoutRepeat is message without said, its cause's message, when it ends with it whole, after nothing or a separator
// (white space, ":", ";", "," or "-"): the chain says it next. What's left loses its trailing separators. Words that only
// end as the cause's message does are the author's own.
func withoutRepeat(message, said string) string {
	before, repeats := strings.CutSuffix(message, said)
	if said == "" || !repeats {
		return message
	}
	last, _ := utf8.DecodeLastRuneInString(before)
	if before != "" && !unicode.IsSpace(last) && !strings.ContainsRune(separators, last) {
		return message
	}
	return strings.TrimRightFunc(before, func(character rune) bool {
		return unicode.IsSpace(character) || strings.ContainsRune(separators, character)
	})
}

// withoutTool is message without the whole message of program, a tool [Request.Run] ran, which ends with what it
// wrote: cut back to where that message starts, at message's start or after a ": " or "(", wherever it does. A message
// that quotes only part of what the tool wrote is the author's own text, as in every SDK.
func withoutTool(message string, program error) string {
	ran, ok := program.(*ToolError)
	if !ok {
		return message
	}
	whole := strings.TrimSpace(ran.Error())
	for from := 0; whole != "" && from <= len(message); {
		at := strings.Index(message[from:], whole)
		if at < 0 {
			break
		}
		at += from
		before := message[:at]
		if before == "" || strings.HasSuffix(before, ": ") || strings.HasSuffix(before, "(") {
			return strings.TrimRight(before, " \t\n:(")
		}
		from = at + 1
	}
	return message
}
