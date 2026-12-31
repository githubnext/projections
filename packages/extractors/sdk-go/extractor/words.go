package extractor

// A failure's summary as messages of the extractor SDKs' English catalog
// (.decisions/0119-producer-words-are-a-catalog-beside-it.md): each an ID of packages/extractors/sdk/messages/en.json and
// its arguments, which every SDK emits alike for the same failure, beside the summary's English, which this SDK writes
// as it always has: it formats no catalog (.decisions/0111-extractor-sdks-language-alone-and-idiomatic.md).

import (
	"os"
	"os/exec"
	"unicode/utf8"
)

// The IDs of the catalog's messages this SDK emits.
const (
	// wordsExtractorFailed is an extractor that ended with an error the SDK has no other words for.
	wordsExtractorFailed = "sdk.extractor-failed"
	// wordsExtractorFailedWithType is [wordsExtractorFailed], with the error's type (`type`).
	wordsExtractorFailedWithType = "sdk.extractor-failed-with-type"
	// wordsPurposeFailed is what the extractor was doing when a tool [Request.Run] ran failed, in its author's words
	// (`purpose`).
	wordsPurposeFailed = "sdk.purpose-failed"
	// wordsToolNotStarted is a tool [Request.Run] couldn't start.
	wordsToolNotStarted = "sdk.tool-not-started"
	// wordsToolExited is a tool that exited with an exit code other than 0.
	wordsToolExited = "sdk.tool-exited"
	// wordsToolStopped is a tool a signal stopped: `by` says whether by its name, its number, or neither.
	wordsToolStopped = "sdk.tool-stopped"
	// wordsToolStdoutNotUTF8 is a tool whose stdout isn't UTF-8.
	wordsToolStdoutNotUTF8 = "sdk.tool-stdout-not-utf8"
	// wordsToolOutputTooLarge is a tool that wrote more to stdout than it was allowed: `over` says which limit, and
	// `setting` which setting raises it.
	wordsToolOutputTooLarge = "sdk.tool-output-too-large"
	// wordsCommandExited is a program os/exec ran that exited with an exit code other than 0.
	wordsCommandExited = "sdk.command-exited"
	// wordsCommandStopped is a program os/exec ran that a signal stopped, as [wordsToolStopped] says which.
	wordsCommandStopped = "sdk.command-stopped"
	// wordsCommandFailed is a program os/exec couldn't run.
	wordsCommandFailed = "sdk.command-failed"
)

// toolOutputSetting is the setting of a command that bounds its stdout below the extraction's limit, as this SDK
// names it ([ToolCommand.MaxStdout]).
const toolOutputSetting = "MaxStdout"

// message is one message of a failure's words: its ID in the SDKs' catalog (sdk.tool-exited) and its arguments, each
// text (a string) or a whole number (an int, such as an exit code or a byte count), never text a number is written in.
type message struct {
	ID   string         `json:"id"`
	Args map[string]any `json:"args"`
}

// said is the message id with args, none when args is nil.
func said(id string, args map[string]any) message {
	if args == nil {
		args = map[string]any{}
	}
	return message{ID: id, Args: args}
}

// wordsOf is parts as a failure's words, each text argument cut as [bounded] cuts a summary: none for no parts or more
// than [maxWords], as a summary partly in other words has none.
func wordsOf(parts ...message) []message {
	if len(parts) == 0 || len(parts) > maxWords {
		return nil
	}
	words := make([]message, 0, len(parts))
	for _, part := range parts {
		args := make(map[string]any, len(part.Args))
		for name, arg := range part.Args {
			if text, ok := arg.(string); ok {
				arg = bounded(text)
			}
			args[name] = arg
		}
		words = append(words, message{ID: part.ID, Args: args})
	}
	return words
}

// ledWords is [led]'s summary as the SDKs' messages: words, how program ended (summary), led by the purpose of
// program, a tool [Request.Run] ran, when it has one; none when [led] cuts the summary, as they'd no longer say it.
func ledWords(program error, summary string, words message) []message {
	text, purpose := purposed(program, summary)
	if purpose == "" {
		return fitting(text, wordsOf(words))
	}
	return fitting(text, wordsOf(said(wordsPurposeFailed, map[string]any{"purpose": purpose}), words))
}

// fitting is words, the words of a summary whose whole text is text: none when [bounded] cuts it, as they'd no longer
// say it.
func fitting(text string, words []message) []message {
	if utf8.RuneCountInString(text) > maxSummaryChars {
		return nil
	}
	return words
}

// endedWords is what [ended] says of program, as the SDKs' message.
func endedWords(program error) message {
	if ran, ok := program.(*ToolError); ok {
		return ran.words()
	}
	exited, ok := program.(*exec.ExitError)
	if !ok {
		return said(wordsCommandFailed, nil)
	}
	if code := exited.ExitCode(); code >= 0 {
		return said(wordsCommandExited, map[string]any{"code": code})
	}
	return said(wordsCommandStopped, stoppedArgs(exited.ProcessState))
}

// words is what [ToolError.Summary] says, as the SDKs' message.
func (e *ToolError) words() message {
	switch e.Failure {
	case ToolNotStarted:
		return said(wordsToolNotStarted, map[string]any{"tool": e.Tool})
	case ToolOutputTooLarge:
		return tooMuchWords(e.Tool, e.Limit, e.Written, e.ExtractionLimit)
	case ToolOutputNotUTF8:
		return said(wordsToolStdoutNotUTF8, nil)
	}
	if e.ExitCode < 0 {
		args := stoppedArgs(e.state())
		args["tool"] = e.Tool
		return said(wordsToolStopped, args)
	}
	return said(wordsToolExited, map[string]any{"tool": e.Tool, "code": e.ExitCode})
}

// stoppedArgs is what stopped the process that ended as state says, as [wordsToolStopped] and [wordsCommandStopped]
// take it ([stoppedBy]): its signal by name when the platform knows it, else by number, or unnamed when state doesn't
// say which.
func stoppedArgs(state *os.ProcessState) map[string]any {
	signal, ok := signalOf(state)
	if !ok {
		return map[string]any{"by": "unnamed"}
	}
	if name, known := knownSignal(signal); known {
		return map[string]any{"by": "name", "signal": name}
	}
	return map[string]any{"by": "number", "signal": int(signal)}
}

// tooMuchWords is what [tooMuch] says, as the SDKs' message: which limit tool wrote past (over), and which setting
// raises it.
func tooMuchWords(tool string, limit, written, extraction int) message {
	args := map[string]any{"tool": tool, "setting": toolOutputSetting, "most": MaxStdout}
	switch {
	case written < 0:
		args["over"] = "most"
		return said(wordsToolOutputTooLarge, args)
	case extraction > 0 && written <= extraction:
		args["over"], args["extraction"] = "command", extraction
	case extraction > 0:
		args["over"], args["extraction"] = "command-and-extraction", extraction
	default:
		args["over"] = "extraction"
	}
	args["written"], args["limit"] = written, limit
	return said(wordsToolOutputTooLarge, args)
}
