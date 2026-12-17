package requestflows

// The built-in's inputs, read from an extractor request.

import (
	"encoding/json"
	"errors"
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
	// FlagChecks are the module's own flag checks (inputs.flagChecks), and Detail what each package draws
	// (inputs.detail).
	FlagChecks []string
	Detail     DetailLevel
}

// inputs are the request's inputs this package reads; goPath and goHelperPath are the runner's.
type inputs struct {
	Module     *string  `json:"module"`
	Patterns   []string `json:"patterns"`
	FlagChecks []string `json:"flagChecks"`
	Detail     *string  `json:"detail"`
}

// ReadOptions reads the built-in's inputs from request, failing as the built-in does on an invalid one.
func ReadOptions(request *extractor.Request) (Options, error) {
	var in inputs
	if err := request.DecodeInputs(&in); err != nil {
		var mistyped *json.UnmarshalTypeError
		if errors.As(err, &mistyped) {
			switch {
			case strings.HasPrefix(mistyped.Field, "flagChecks"):
				return Options{}, flagChecksError()
			case mistyped.Field == "detail":
				return Options{}, detailError()
			}
		}
		return Options{}, err
	}
	options := Options{Patterns: in.Patterns, FlagChecks: in.FlagChecks}
	if in.Module != nil {
		options.Module = strings.Trim(filepath.ToSlash(filepath.Clean(*in.Module)), "/")
		if options.Module == "." {
			options.Module = ""
		}
	}
	if options.Patterns == nil {
		options.Patterns = []string{"./..."}
	}
	if len(options.Patterns) == 0 {
		return Options{}, fmt.Errorf("inputs.patterns must contain Go package patterns, not command flags")
	}
	for _, pattern := range options.Patterns {
		if strings.HasPrefix(pattern, "-") {
			return Options{}, fmt.Errorf("inputs.patterns must contain Go package patterns, not command flags")
		}
	}
	for _, name := range options.FlagChecks {
		if strings.TrimSpace(name) == "" {
			return Options{}, flagChecksError()
		}
	}
	detail := ""
	if in.Detail != nil {
		detail = *in.Detail
	}
	level, err := ParseDetail(detail)
	if err != nil {
		return Options{}, err
	}
	options.Detail = level
	return options, nil
}

func flagChecksError() error {
	return fmt.Errorf("inputs.flagChecks must be a list of function names, such as [\"internal/flags.(*Flags).Enabled\"]")
}

// own is options with slices of their own, for a composition to change without changing what the extraction loads.
func (o Options) own() Options {
	o.Patterns = slices.Clone(o.Patterns)
	o.FlagChecks = slices.Clone(o.FlagChecks)
	return o
}
