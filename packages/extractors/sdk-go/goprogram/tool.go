package goprogram

import (
	"bytes"
	"fmt"
	"strings"

	"github.com/githubnext/projections/packages/extractors/sdk-go/extractor"
)

// goCommand runs go with args in dir: what it writes to stdout, or a toolError with what it wrote to stderr.
func goCommand(dir string, args ...string) ([]byte, error) {
	command := extractor.NewLaunch("Loading the Go packages", "go", args...)
	command.Dir = dir
	var stderr bytes.Buffer
	command.Stderr = &stderr
	output, err := command.Output()
	if err != nil {
		said := strings.TrimSpace(stderr.String())
		first, _, _ := strings.Cut(said, "\n")
		if first == "" {
			first = err.Error()
		}
		return nil, &toolError{
			text:    fmt.Sprintf("go %s: %v\n%s", strings.Join(args, " "), err, said),
			summary: fmt.Sprintf("go %s failed", args[0]),
			first:   first,
		}
	}
	return output, nil
}

// toolError is the Go toolchain failing: Go's own words, which quote the source and the environment, are its text, for
// the run's log; the failure an extractor reports is the loader's words, with Go's first line as its first error.
type toolError struct {
	text    string
	summary string
	first   string
}

func (e *toolError) Error() string { return e.text }

// Unwrap is the failure an extractor reports.
func (e *toolError) Unwrap() error {
	return &extractor.Failed{Summary: e.summary, First: &extractor.Diagnostic{Message: e.first}}
}
