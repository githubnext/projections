package main

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"os/exec"

	"github.com/githubnext/projections/packages/extractors/sdk-go/extractor"
)

// failureCase is the environment variable that hands a failures case to the extractor this driver runs as.
const failureCase = "PROJECTIONS_CONFORMANCE_FAILURE"

// failureOf is a failures case: the warnings its extractor reports, then the error it raises or the failure it says.
type failureOf struct {
	Warnings []string          `json:"warnings"`
	Raise    []string          `json:"raise"`
	Fail     []json.RawMessage `json:"fail"`
	Stdin    json.RawMessage   `json:"stdin"`
}

// failures runs the case's extractor as a process of its own, through extractor.Main, as the runner runs one: its
// failure report and exit status.
func failures(text json.RawMessage) (any, error) {
	var c failureOf
	if err := json.Unmarshal(text, &c); err != nil {
		return nil, err
	}
	executable, err := os.Executable()
	if err != nil {
		return nil, err
	}
	command := exec.Command(executable, "--extract")
	command.Env = append(os.Environ(), failureCase+"="+string(text))
	command.Stdin = bytes.NewReader(c.Stdin)
	var stdout bytes.Buffer
	command.Stdout = &stdout
	err = command.Run()
	var exit *exec.ExitError
	if err != nil && !errors.As(err, &exit) {
		return nil, err
	}
	report, err := raw(stdout.Bytes())
	if err != nil {
		return nil, fmt.Errorf("the extractor wrote no failure report: %w (%q)", err, stdout.String())
	}
	return map[string]any{"exit": command.ProcessState.ExitCode(), "report": report}, nil
}

// extract is the case's extractor: it warns, then returns the error the case raises, each message wrapping the next.
func extract(request *extractor.Request) (extractor.Extraction, error) {
	var c failureOf
	if err := json.Unmarshal([]byte(os.Getenv(failureCase)), &c); err != nil {
		return extractor.Extraction{}, err
	}
	for _, warning := range c.Warnings {
		if err := request.Warn(extractor.Diagnostic{Message: warning}); err != nil {
			return extractor.Extraction{}, err
		}
	}
	if c.Fail != nil {
		var summary string
		if err := json.Unmarshal(c.Fail[0], &summary); err != nil {
			return extractor.Extraction{}, err
		}
		var first *extractor.Diagnostic
		if len(c.Fail) > 1 {
			first = &extractor.Diagnostic{}
			if err := json.Unmarshal(c.Fail[1], first); err != nil {
				return extractor.Extraction{}, err
			}
		}
		return extractor.Extraction{}, extractor.Fail(summary, first)
	}
	err := errors.New(c.Raise[len(c.Raise)-1])
	for i := len(c.Raise) - 2; i >= 0; i-- {
		err = fmt.Errorf("%s: %w", c.Raise[i], err)
	}
	return extractor.Extraction{}, err
}
