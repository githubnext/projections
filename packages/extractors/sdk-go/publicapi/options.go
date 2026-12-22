package publicapi

// The built-in's inputs, read from an extractor request.

import (
	"fmt"
	"path/filepath"
	"slices"
	"strings"

	"github.com/githubnext/projections/packages/extractors/sdk-go/extractor"
)

// Options are the built-in's inputs, read from an extractor request by ReadOptions.
type Options struct {
	// Module is the module's directory relative to the project root (inputs.module), empty for the root; Patterns the
	// package patterns, relative to it (inputs.patterns, default ./...).
	Module   string
	Patterns []string
}

// inputs are the request's inputs this package reads; goPath and goHelperPath are the runner's.
type inputs struct {
	Module   *string  `json:"module"`
	Patterns []string `json:"patterns"`
}

// patternsError is the failure of patterns that aren't Go package patterns.
const patternsError = "inputs.patterns must contain Go package patterns, not command flags"

// The summaries of the failures of inputs that aren't what the built-in reads: its own words, shared beyond the run's
// log, with what was wrong as the first error.
const (
	inputsSummary   = "The definition's inputs aren't the types this extractor reads: fix the input the first error names"
	moduleSummary   = "inputs.module isn't a directory inside the repository: set it to the Go module's directory, relative to the repository's root"
	patternsSummary = "inputs.patterns isn't a list of Go package patterns: set it to patterns relative to the module, such as ./..., not command flags"
)

// ReadOptions reads the built-in's inputs from request, failing as the built-in does on an invalid one.
func ReadOptions(request *extractor.Request) (Options, error) {
	var in inputs
	if err := request.DecodeInputs(&in); err != nil {
		return Options{}, extractor.Fail(inputsSummary, &extractor.Diagnostic{Message: err.Error()})
	}
	options := Options{Patterns: in.Patterns}
	if in.Module != nil {
		options.Module = strings.Trim(filepath.ToSlash(filepath.Clean(*in.Module)), "/")
		if options.Module == "." {
			options.Module = ""
		}
		if options.Module == ".." || strings.HasPrefix(options.Module, "../") || filepath.IsAbs(*in.Module) {
			return Options{}, extractor.Fail(moduleSummary, &extractor.Diagnostic{
				Message: fmt.Sprintf("inputs.module must be a directory inside the repository: %s", *in.Module)})
		}
	}
	if options.Patterns == nil {
		options.Patterns = []string{"./..."}
	}
	if len(options.Patterns) == 0 {
		return Options{}, extractor.Fail(patternsSummary, &extractor.Diagnostic{Message: patternsError})
	}
	for _, pattern := range options.Patterns {
		if strings.HasPrefix(pattern, "-") {
			return Options{}, extractor.Fail(patternsSummary, &extractor.Diagnostic{Message: patternsError})
		}
	}
	return options, nil
}

// own is options with slices of their own, for a composition to change without changing what the extraction loads.
func (o Options) own() Options {
	o.Patterns = slices.Clone(o.Patterns)
	return o
}
