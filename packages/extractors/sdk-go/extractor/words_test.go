package extractor

import (
	"encoding/json"
	"errors"
	"fmt"
	"os/exec"
	"runtime"
	"strings"
	"testing"
)

// wordsJSON is err's failure's words, as a failure report writes them: "null" when it has none.
func wordsJSON(t *testing.T, err error, summaries Summaries) string {
	t.Helper()
	_, words := summarized(err, summaries)
	text, marshalErr := json.Marshal(words)
	if marshalErr != nil {
		t.Fatal(marshalErr)
	}
	return string(text)
}

func TestAFailedToolUnderAPurposeIsSaidAsThePurposeThenHowItEnded(t *testing.T) {
	needsShell(t)
	command := shell("exit 3")
	command.Purpose = "Building  the\napp"
	failed := toolErr(t, requestFor(t, nil, true), command)
	if got := failedOf(failed).Summary; got != "Building the app failed: /bin/sh exited with exit code 3" {
		t.Fatalf("summary %q", got)
	}
	want := `[{"id":"sdk.purpose-failed","args":{"purpose":"Building the app"}},{"id":"sdk.tool-exited","args":{"code":3,"tool":"/bin/sh"}}]`
	if got := wordsJSON(t, fmt.Errorf("Cannot build: %w", failed), SummariesSDK); got != want {
		t.Fatalf("words %s", got)
	}
}

func TestAToolThatNeverStartedOrThatASignalStoppedIsSaidInTheCatalogsWords(t *testing.T) {
	missing := toolErr(t, requestFor(t, nil, true), ToolCommand{Tool: "not-anywhere"})
	if got := wordsJSON(t, missing, SummariesSDK); got != `[{"id":"sdk.tool-not-started","args":{"tool":"not-anywhere"}}]` {
		t.Fatalf("words %s", got)
	}
	needsShell(t)
	if runtime.GOOS == "windows" {
		t.Skip("a Unix signal")
	}
	stopped := toolErr(t, requestFor(t, nil, true), shell("kill -KILL $$"))
	if got := wordsJSON(t, stopped, SummariesSDK); got != `[{"id":"sdk.tool-stopped","args":{"by":"name","signal":"SIGKILL","tool":"/bin/sh"}}]` {
		t.Fatalf("words %s", got)
	}
	if got := stoppedArgs(nil); fmt.Sprint(got) != "map[by:unnamed]" {
		t.Fatalf("args %v", got)
	}
}

func TestACommandOsExecRanIsSaidWithoutItsProgram(t *testing.T) {
	needsShell(t)
	exited := exec.Command("/bin/sh", "-c", "exit 3").Run()
	if got := wordsJSON(t, fmt.Errorf("Cannot fetch: %w", exited), SummariesSDK); got != `[{"id":"sdk.command-exited","args":{"code":3}}]` {
		t.Fatalf("words %s", got)
	}
	if runtime.GOOS == "windows" {
		t.Skip("a Unix signal")
	}
	killed := exec.Command("/bin/sh", "-c", "kill -KILL $$").Run()
	if got := wordsJSON(t, killed, SummariesSDK); got != `[{"id":"sdk.command-stopped","args":{"by":"name","signal":"SIGKILL"}}]` {
		t.Fatalf("words %s", got)
	}
}

func TestAToolThatWroteTooMuchSaysWhichLimitAndSetting(t *testing.T) {
	needsShell(t)
	request := requestFor(t, map[string]any{"maxOutputBytes": 2000}, true)
	command := shell("head -c 1500 /dev/zero")
	command.MaxStdout = 1000
	failed := toolErr(t, request, command)
	want := `[{"id":"sdk.tool-output-too-large","args":{"extraction":2000,"limit":1000,"most":134217728,"over":"command","setting":"MaxStdout","tool":"/bin/sh","written":1500}}]`
	if got := wordsJSON(t, failed, SummariesSDK); got != want {
		t.Fatalf("words %s", got)
	}
}

func TestAnErrorWithoutWordsSaysTheExtractorFailed(t *testing.T) {
	if got := wordsJSON(t, errors.New("Cannot read s3cr3t.yaml"), SummariesSDK); got != `[{"id":"sdk.extractor-failed","args":{}}]` {
		t.Fatalf("words %s", got)
	}
	if got := wordsJSON(t, panicking{}, SummariesSDK); got != `[{"id":"sdk.extractor-failed-with-type","args":{"type":"extractor.panicking"}}]` {
		t.Fatalf("words %s", got)
	}
}

func TestWordsThatArentTheSDKsAreNone(t *testing.T) {
	// An author's own summary, and messages the extractor chose to share.
	reported := fmt.Errorf("outer: %w", Fail("Nothing to read", nil))
	if got := wordsJSON(t, reported, SummariesSDK); got != "null" {
		t.Fatalf("words %s", got)
	}
	if got := wordsJSON(t, errors.New("the file is empty"), SummariesMessages); got != "null" {
		t.Fatalf("words %s", got)
	}
	// An error whose message panics falls back to the shared words, which shared messages still don't carry.
	if got := wordsJSON(t, panicking{}, SummariesMessages); got != "null" {
		t.Fatalf("words %s", got)
	}
	failed, words := summarized(errors.New("x"), SummariesSDK)
	if report := string(failureReport(failed, words, nil)); !strings.Contains(report, `"words":[{"id":"sdk.extractor-failed","args":{}}]`) {
		t.Fatalf("report %s", report)
	}
	if report := string(FailureReport(failed, nil)); strings.Contains(report, "words") {
		t.Fatalf("report %s", report)
	}
}

func TestAFailuresWordsAreBoundedAsItsSummaryIs(t *testing.T) {
	long := strings.Repeat("word ", 400)
	words := wordsOf(said(wordsPurposeFailed, map[string]any{"purpose": long}))
	if got := words[0].Args["purpose"].(string); got != bounded(long) || !strings.HasSuffix(got, "…") {
		t.Fatalf("purpose %q", got)
	}
	if wordsOf(make([]message, maxWords+1)...) != nil {
		t.Fatal("more than maxWords messages are none")
	}
}

func TestASummaryCutToItsBoundHasNoWordsWhichWouldSayMore(t *testing.T) {
	needsShell(t)
	purposed := func(purpose string) error {
		command := shell("exit 3")
		command.Purpose = purpose
		return toolErr(t, requestFor(t, nil, true), command)
	}
	if _, words := summarized(purposed("Building"), SummariesSDK); len(words) != 2 {
		t.Fatalf("words %v", words)
	}
	failed, words := summarized(purposed(strings.Repeat("Building ", 120)), SummariesSDK)
	if !strings.HasSuffix(failed.Summary, "…") {
		t.Fatalf("summary %q", failed.Summary)
	}
	if words != nil {
		t.Fatalf("words %v", words)
	}
}

func TestAToolsCutSummaryWithoutAPurposeHasNoWordsEither(t *testing.T) {
	tool := strings.Repeat("t", 1200)
	if words := ledWords(errors.New("failed"), tool+" exited with code 3", said(wordsToolExited, map[string]any{"tool": tool, "code": 3})); words != nil {
		t.Fatalf("words %v", words)
	}
	if words := ledWords(errors.New("failed"), "sh exited with code 3", said(wordsToolExited, map[string]any{"tool": "sh", "code": 3})); len(words) != 1 {
		t.Fatalf("words %v", words)
	}
}

func TestASizeIsSaidInWholeTenthsWithAHalfRoundedUpAsTheCatalogSaysIt(t *testing.T) {
	for bytes, want := range map[int]string{1310720: "1.3 MiB", 1153433: "1.1 MiB", 2097151: "2.0 MiB", 3 << 20: "3 MiB"} {
		if got := sizeText(bytes); got != want {
			t.Errorf("sizeText(%d) = %q, want %q", bytes, got, want)
		}
	}
}
