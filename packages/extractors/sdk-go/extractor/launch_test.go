package extractor

import (
	"encoding/json"
	"testing"
)

func TestALaunchIsRecordedWithHowItEnded(t *testing.T) {
	if _, err := NewLaunch("Checking Git", "git", "--version").Output(); err != nil {
		t.Skip("git isn't on PATH:", err)
	}
	started := StartedPrograms()
	last := started[len(started)-1]
	if last.Purpose != "Checking Git" || last.Outcome != outcomeExited || last.ExitCode == nil || *last.ExitCode != 0 {
		t.Fatalf("recorded %+v", last)
	}
}

func TestTheRecordIsReportedOnlyWhenTheRunnerAsks(t *testing.T) {
	_ = NewLaunch("", "definitely-not-a-program").Run()
	t.Setenv(ReportStarted, "")
	if got := string(withStarted([]byte("{\"protocolVersion\":0}\n"))); got != "{\"protocolVersion\":0}\n" {
		t.Fatalf("reported unasked: %s", got)
	}
	t.Setenv(ReportStarted, "1")
	for _, document := range []string{"{\"protocolVersion\":0}\n", "{}"} {
		var got struct {
			Started []Started `json:"started"`
		}
		if err := json.Unmarshal(withStarted([]byte(document)), &got); err != nil {
			t.Fatal(err)
		}
		last := got.Started[len(got.Started)-1]
		if last.Program != "definitely-not-a-program" || last.Purpose != "" || last.Outcome != outcomeNotStarted || last.Reason == "" {
			t.Fatalf("reported %+v in %s", last, document)
		}
	}
}
