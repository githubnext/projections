package main

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"os/exec"
	"slices"
	"strings"

	"github.com/githubnext/projections/packages/extractors/sdk-go/extractor"
)

// startedOf is a started case: the request its extractor reads, whether the runner asks for `started`, and the tools
// it runs.
type startedOf struct {
	Stdin  json.RawMessage `json:"stdin"`
	Report bool            `json:"report"`
	Tools  []struct {
		Command []string `json:"command"`
		Purpose string   `json:"purpose"`
	} `json:"tools"`
}

// started runs the case's extractor as a process of its own, through extractor.Run, as the runner runs one, with the
// runner's PROJECTIONS_REPORT_STARTED when the case reports: its exit status and the document it wrote.
func started(text json.RawMessage) (any, error) {
	var c startedOf
	if err := json.Unmarshal(text, &c); err != nil {
		return nil, err
	}
	executable, err := os.Executable()
	if err != nil {
		return nil, err
	}
	command := exec.Command(executable, "--started")
	command.Env = slices.DeleteFunc(os.Environ(), func(variable string) bool {
		return strings.HasPrefix(variable, extractor.ReportStarted+"=")
	})
	command.Env = append(command.Env, resultCase+"="+string(text))
	if c.Report {
		command.Env = append(command.Env, extractor.ReportStarted+"=1")
	}
	command.Stdin = bytes.NewReader(c.Stdin)
	var stdout bytes.Buffer
	command.Stdout = &stdout
	command.Stderr = os.Stderr
	err = command.Run()
	var exit *exec.ExitError
	if err != nil && !errors.As(err, &exit) {
		return nil, err
	}
	document, err := raw(stdout.Bytes())
	if err != nil {
		return nil, fmt.Errorf("the extractor wrote no document: %w (%q)", err, stdout.String())
	}
	return map[string]any{"exit": command.ProcessState.ExitCode(), "document": document}, nil
}

// starting is the case's extractor: it runs each tool with the tool runner, in the project's directory, given its
// purpose when it has one, then returns an extraction with no items; the first tool that fails fails it.
func starting() {
	var c startedOf
	if err := json.Unmarshal([]byte(os.Getenv(resultCase)), &c); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(2)
	}
	extractor.Run(func(request *extractor.Request) (extractor.Extraction, error) {
		for _, tool := range c.Tools {
			if _, err := request.Run(extractor.ToolCommand{Tool: tool.Command[0], Args: tool.Command[1:], Purpose: tool.Purpose}); err != nil {
				return extractor.Extraction{}, err
			}
		}
		return extractor.Extraction{}, nil
	})
}
