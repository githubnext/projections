package extractor

// The Go SDK starts programs through one recorded place, so a run lists what that code started: this file. The tool
// runner ([Request.Run]), the SDK's own Git and the built-ins' programs start theirs through [NewLaunch], which records
// each ([Started]). When the runner asks ([ReportStarted]) the extractor reports the record beside its extraction or
// failure report as `started` (docs/contracts/extractor-started.md), which the runner adds to its own. The record is an
// audit trail of that code, not a guarantee: what those programs start, and what third-party libraries start
// internally, is invisible to it.

import (
	"encoding/json"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"sync"
	"unicode/utf8"
)

// ReportStarted is the variable the runner sets, to `1`, when it reads `started` beside the extraction or failure
// report: without it, an extractor reports nothing, as a runner that doesn't read the name would reject it.
const ReportStarted = "PROJECTIONS_REPORT_STARTED"

// Started is a program the SDK started, as `started` carries it: the program as started, the purpose its code gave
// (empty when it gave none), the directory it ran in and its outcome, `running` (not seen to end), `exited` with its
// ExitCode, `ended` without one (a signal) or `not-started`, each with a Reason, or `stopped` by the code that started
// it.
type Started struct {
	// Program is the program as started: as resolved, when it was.
	Program string `json:"program"`
	// Purpose is why its code started it; empty when it gave no reason.
	Purpose string `json:"purpose,omitempty"`
	// Directory is the absolute directory it ran in.
	Directory string `json:"directory"`
	// Outcome is how it ended: running, exited, ended, not-started or stopped.
	Outcome string `json:"outcome"`
	// ExitCode is its exit code, when it exited.
	ExitCode *int `json:"exitCode,omitempty"`
	// Reason is why it ended without an exit code, or didn't start.
	Reason string `json:"reason,omitempty"`
}

// The outcomes a start has.
const (
	outcomeRunning    = "running"
	outcomeExited     = "exited"
	outcomeEnded      = "ended"
	outcomeNotStarted = "not-started"
	outcomeStopped    = "stopped"
)

// starts is the latest [MaxStarted] starts, oldest first, held by startsLock.
var (
	starts     []*Started
	startsLock sync.Mutex
)

// Launch is a program about to start for a purpose: an [exec.Cmd] to configure, started only by its own Start, Run or
// Output, which record it, and which its Wait says the end of. Make one with [NewLaunch].
type Launch struct {
	*exec.Cmd
	purpose string
	start   *Started
}

// NewLaunch is name with args, to start for purpose (said in the record of the programs started; empty for none),
// configured as [exec.Command] configures it.
func NewLaunch(purpose, name string, args ...string) *Launch {
	return &Launch{Cmd: exec.Command(name, args...), purpose: purpose}
}

// Start starts the program, recorded as started, or as not started, with why, when it can't start.
func (l *Launch) Start() error {
	l.start = record(l.Path, l.purpose, l.Dir)
	if err := l.Cmd.Start(); err != nil {
		l.start.set(outcomeNotStarted, nil, err.Error())
		return err
	}
	return nil
}

// Wait waits for the program to end, which the record says.
func (l *Launch) Wait() error {
	err := l.Cmd.Wait()
	l.ended()
	return err
}

// Run starts the program and waits for it to end, as [exec.Cmd.Run] does, recorded.
func (l *Launch) Run() error {
	if err := l.Start(); err != nil {
		return err
	}
	return l.Wait()
}

// Output runs the program and is what it wrote to stdout, as [exec.Cmd.Output] does, recorded.
func (l *Launch) Output() ([]byte, error) {
	return l.recorded(l.Cmd.Output)
}

// CombinedOutput runs the program and is what it wrote to stdout and stderr, as [exec.Cmd.CombinedOutput] does,
// recorded.
func (l *Launch) CombinedOutput() ([]byte, error) {
	return l.recorded(l.Cmd.CombinedOutput)
}

// recorded is what run, one of [exec.Cmd]'s own ways to run the program, gives, the program recorded as it ran.
func (l *Launch) recorded(run func() ([]byte, error)) ([]byte, error) {
	l.start = record(l.Path, l.purpose, l.Dir)
	output, err := run()
	if l.ProcessState == nil && err != nil {
		l.start.set(outcomeNotStarted, nil, err.Error())
	} else {
		l.ended()
	}
	return output, err
}

// Stopped says the code that started the program stopped it (it wrote too much, or wasn't needed any more).
func (l *Launch) Stopped() {
	if l.start != nil {
		l.start.set(outcomeStopped, nil, "")
	}
}

// ended says how the program ended, as its process state says it.
func (l *Launch) ended() {
	state := l.ProcessState
	if l.start == nil || state == nil {
		return
	}
	if code := state.ExitCode(); code >= 0 {
		l.start.set(outcomeExited, &code, "")
	} else {
		l.start.set(outcomeEnded, nil, state.String())
	}
}

// notStarted records that program couldn't start for purpose in directory, for err: one the SDK found no program for.
func notStarted(program, purpose, directory string, err error) {
	record(program, purpose, directory).set(outcomeNotStarted, nil, err.Error())
}

// cut is text cut to [maxStartedFieldChars] characters, with an ellipsis.
func cut(text string) string {
	if utf8.RuneCountInString(text) <= maxStartedFieldChars {
		return text
	}
	return string([]rune(text)[:maxStartedFieldChars]) + "\u2026"
}

// record records a start of program for purpose in directory (this process's when empty, and relative to it when
// relative), running until its end is said.
func record(program, purpose, directory string) *Started {
	if directory == "" {
		directory = "."
	}
	if absolute, err := filepath.Abs(directory); err == nil {
		directory = absolute
	}
	start := &Started{Program: cut(program), Purpose: cut(strings.TrimSpace(purpose)), Directory: cut(directory), Outcome: outcomeRunning}
	startsLock.Lock()
	defer startsLock.Unlock()
	starts = append(starts, start)
	if len(starts) > MaxStarted {
		starts = starts[len(starts)-MaxStarted:]
	}
	return start
}

// set says how the start ended.
func (s *Started) set(outcome string, exitCode *int, reason string) {
	startsLock.Lock()
	defer startsLock.Unlock()
	s.Outcome, s.ExitCode, s.Reason = outcome, exitCode, cut(reason)
}

// StartedPrograms is the programs this process started, oldest first, as `started` carries them: at most
// [MaxStarted], the latest.
func StartedPrograms() []Started {
	startsLock.Lock()
	defer startsLock.Unlock()
	copies := make([]Started, len(starts))
	for i, start := range starts {
		copies[i] = *start
	}
	return copies
}

// withStarted is document (an extraction or a failure report, a JSON object) with `started` when the runner asks for
// it ([ReportStarted]) and there is any; otherwise as it is, as a runner that doesn't ask would reject the name.
func withStarted(document []byte) []byte {
	started := StartedPrograms()
	if os.Getenv(ReportStarted) != "1" || len(started) == 0 {
		return document
	}
	text, err := marshal(started)
	if err != nil {
		// Strings and numbers only: it always marshals.
		panic(err)
	}
	body := strings.TrimRight(string(document), " \t\r\n")
	if !strings.HasSuffix(body, "}") {
		return document
	}
	separator := ","
	if strings.TrimSpace(body[:len(body)-1]) == "{" {
		separator = ""
	}
	joined := body[:len(body)-1] + separator + `"started":` + strings.TrimRight(string(text), "\n") + "}" + string(document[len(body):])
	// A JSON object still: the record is what the runner reads, never what breaks the document.
	if !json.Valid([]byte(joined)) {
		return document
	}
	return []byte(joined)
}
