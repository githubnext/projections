package main

import (
	"bytes"
	"encoding/json"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"
)

// The test binary runs the extractor itself when asked, so the tests run it as the runner does: a request on stdin,
// the extraction on stdout or a message on stderr.
func TestMain(m *testing.M) {
	if os.Getenv("FLAGS_EXTRACTOR_RUN") == "1" {
		main()
		os.Exit(0)
	}
	os.Exit(m.Run())
}

func run(t *testing.T, request string) (stdout, stderr string, code int) {
	t.Helper()
	command := exec.Command(os.Args[0])
	command.Env = append(os.Environ(), "FLAGS_EXTRACTOR_RUN=1")
	command.Stdin = strings.NewReader(request)
	var out, errs bytes.Buffer
	command.Stdout, command.Stderr = &out, &errs
	err := command.Run()
	if exit, ok := err.(*exec.ExitError); ok {
		code = exit.ExitCode()
	} else if err != nil {
		t.Fatal(err)
	}
	return out.String(), errs.String(), code
}

func request(root string) string {
	text, _ := json.Marshal(map[string]any{
		"protocolVersion": 0,
		"projection":      map[string]any{"id": "flags", "definition": map[string]any{"id": "flags"}},
		"repository": map[string]any{
			"mode": "materialized", "root": root,
			"revision": map[string]any{"kind": "working-tree", "ref": "WORKTREE", "commit": "", "dirty": true},
		},
		"capabilities": map[string]any{"trusted": true, "network": false},
	})
	return string(text)
}

func TestTheExtractorWritesItsExtraction(t *testing.T) {
	root := t.TempDir()
	if err := os.MkdirAll(filepath.Join(root, "app"), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(root, "app", "flags.txt"), []byte("beta\n\nalpha\n"), 0o600); err != nil {
		t.Fatal(err)
	}
	stdout, stderr, code := run(t, request(root))
	want := `{"protocolVersion":0,"schema":"graph/v0","entities":[` +
		`{"id":"file:app/flags.txt","kind":"file","label":"app/flags.txt"},` +
		`{"id":"flag:alpha","kind":"flag","label":"alpha","evidence":[{"kind":"file","source":"app/flags.txt","location":{"line":3}}]},` +
		`{"id":"flag:beta","kind":"flag","label":"beta","evidence":[{"kind":"file","source":"app/flags.txt","location":{"line":1}}]}],` +
		`"relationships":[{"id":"declares:app/flags.txt>alpha","kind":"declares","from":"file:app/flags.txt","to":"flag:alpha"},` +
		`{"id":"declares:app/flags.txt>beta","kind":"declares","from":"file:app/flags.txt","to":"flag:beta"}],"presence":"present"}`
	if code != 0 || stdout != want || stderr != "" {
		t.Fatalf("exit %d\nstdout %s\nstderr %s\nwant %s", code, stdout, stderr, want)
	}
}

func TestARevisionWithoutFlagsIsAbsent(t *testing.T) {
	stdout, stderr, code := run(t, request(t.TempDir()))
	want := `{"protocolVersion":0,"schema":"graph/v0","entities":[],"relationships":[],"missingInputs":["**/flags.txt"],"presence":"absent"}`
	if code != 0 || stdout != want || stderr != "" {
		t.Fatalf("exit %d\nstdout %s\nstderr %s\nwant %s", code, stdout, stderr, want)
	}
}

func TestAFlagDeclaredTwiceIsOneFlag(t *testing.T) {
	root := t.TempDir()
	for name, text := range map[string]string{"a/flags.txt": "beta\nbeta\n", "b/flags.txt": "beta\n"} {
		path := filepath.Join(root, filepath.FromSlash(name))
		if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(path, []byte(text), 0o600); err != nil {
			t.Fatal(err)
		}
	}
	stdout, stderr, code := run(t, request(root))
	want := `{"protocolVersion":0,"schema":"graph/v0","entities":[` +
		`{"id":"file:a/flags.txt","kind":"file","label":"a/flags.txt"},` +
		`{"id":"file:b/flags.txt","kind":"file","label":"b/flags.txt"},` +
		`{"id":"flag:beta","kind":"flag","label":"beta","evidence":[` +
		`{"kind":"file","source":"a/flags.txt","location":{"line":1}},` +
		`{"kind":"file","source":"a/flags.txt","location":{"line":2}},` +
		`{"kind":"file","source":"b/flags.txt","location":{"line":1}}]}],` +
		`"relationships":[{"id":"declares:a/flags.txt>beta","kind":"declares","from":"file:a/flags.txt","to":"flag:beta"},` +
		`{"id":"declares:b/flags.txt>beta","kind":"declares","from":"file:b/flags.txt","to":"flag:beta"}],"presence":"present"}`
	if code != 0 || stdout != want || stderr != "" {
		t.Fatalf("exit %d\nstdout %s\nstderr %s\nwant %s", code, stdout, stderr, want)
	}
}

func TestAFailureIsAReportOnStdoutAndAMessageOnStderr(t *testing.T) {
	stdout, stderr, code := run(t, `{"protocolVersion":1}`)
	said := "The extractor request has protocolVersion 1; this module speaks 0. Use the module of the Projections that runs the extractor"
	// The summary is only the SDK's words, also said as the SDKs' messages; the message goes to stderr, the run's log the
	// summary points to.
	report := `{"protocolVersion":0,"failure":{"summary":"The extractor failed","words":[{"id":"sdk.extractor-failed","args":{}}]}}`
	if code != 1 || stdout != report || stderr != "error: "+said+"\n" {
		t.Fatalf("exit %d\nstdout %q\nstderr %q", code, stdout, stderr)
	}
}
