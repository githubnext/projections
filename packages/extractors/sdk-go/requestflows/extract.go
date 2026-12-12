package requestflows

// Running a composition: as the go-request-flows built-in does, and as an extension (a custom extractor) does.

import (
	"fmt"
	"path/filepath"
	"strings"

	"github.com/githubnext/projections/packages/extractors/sdk-go/extractor"
	"github.com/githubnext/projections/packages/extractors/sdk-go/goprogram"
)

// Schema is the schema of the extraction a composition writes.
const Schema = "architecture/v0"

// Limitations are what the built-in's analysis always leaves out, listed first in metadata.limitations.
var Limitations = []string{
	"Routes are those registered with a constant path through net/http, chi, gorilla/mux, gin, echo or fiber; a path built at run time is shown as the expression in braces, and routes registered by reflection or from configuration aren't found.",
	"Router values are followed through variables, fields, parameters, results and interface methods without regard to order, so a router passed to the same function from two places gets both prefixes; middleware added with Use applies to every route of its router (below its prefix, for fiber), wherever it was registered.",
	"Flows follow static calls, function values the code refers to (a closure or method value is taken to run), interface calls resolved to every module type that implements the interface in the packages the serving main packages import, " +
		"and calls through a struct field, a package variable, a module function's parameter or a constructor's http.Handler result to everything the module stores, passes or returns there; " +
		"a call through a function-typed local reaches the module functions assigned to it, and other calls through locals, and reflection, aren't followed.",
	"A flow ends where it leaves the module at a known client library; the module's own packages are followed only where inputs.patterns matches them. An HTTP client call names the host of a constant URL among its arguments, or else of those the calling function spells, " +
		"or else of the one its package spells, and never a host on this machine (localhost, 127.0.0.1, ::1); a package whose name ends in test is test support and skipped.",
	"A function with one caller in its own package is folded into that caller; a call reads or writes a store by its client method's name (an unrecognized method only calls), and a feature flag is named only by a constant key; a package-level variable's initializer isn't followed.",
}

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
		if strings.Contains(err.Error(), "flagChecks") {
			return Options{}, flagChecksError()
		}
		if strings.Contains(err.Error(), "detail") {
			_, invalid := ParseDetail("invalid")
			return Options{}, invalid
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

// Run runs passes over analysis, whose module is in root (the directory evidence is relative to), and returns the
// extraction: its items, and metadata naming the module, the router libraries, what each entry point reaches and the
// limitations.
func Run(analysis *Analysis, root string, options Options, passes Passes) (extractor.Extraction, error) {
	absolute, err := filepath.Abs(root)
	if err != nil {
		return extractor.Extraction{}, err
	}
	flow := &Flow{Analysis: analysis, Options: options, Graph: NewGraph(), Metadata: map[string]any{}, frameworks: map[string]bool{},
		root: absolute}
	for _, pass := range passes {
		if err := flow.run(pass); err != nil {
			return extractor.Extraction{}, err
		}
	}
	return flow.extraction(), nil
}

// run runs pass, its failure (or panic) an error naming it.
func (f *Flow) run(pass Pass) (err error) {
	if pass.Run == nil {
		return fmt.Errorf("pass %q has no Run function", pass.Name)
	}
	defer func() {
		if recovered := recover(); recovered != nil {
			err = fmt.Errorf("pass %q failed: %v", pass.Name, recovered)
		}
	}()
	if err := pass.Run(f); err != nil {
		return fmt.Errorf("pass %q: %w", pass.Name, err)
	}
	return nil
}

// extraction is the flow as an extraction, its evidence relative to the project root.
func (f *Flow) extraction() extractor.Extraction {
	var entities []extractor.Entity
	for _, e := range f.Graph.Entities() {
		entity := *e
		if f.Options.Module != "" {
			evidence := make([]extractor.Evidence, len(entity.Evidence))
			for i, item := range entity.Evidence {
				item.Source = f.Options.Module + "/" + strings.TrimPrefix(item.Source, "./")
				evidence[i] = item
			}
			entity.Evidence = evidence
		}
		entities = append(entities, entity)
	}
	var relationships []extractor.Relationship
	for _, r := range f.Graph.Relationships() {
		relationships = append(relationships, *r)
	}
	frameworks := sortedKeys(f.frameworks)
	metadata := map[string]any{"ecosystem": "go", "module": f.Module(), "frameworks": frameworks}
	for key, value := range f.Metadata {
		metadata[key] = value
	}
	if _, ok := metadata["reaches"]; !ok {
		metadata["reaches"] = map[string]any{}
	}
	metadata["limitations"] = append(append([]string{}, Limitations...), f.Limitations()...)
	return extractor.Extraction{Schema: Schema, Entities: entities, Relationships: relationships, Metadata: metadata,
		Volatile: f.volatile, Presence: extractor.Present}
}

// Extract is a composition's extraction of the project the request names: absent when the revision has no module (its
// go.mod, or at the root a go.work) or none of the patterns' directories, else compose(options) run over the module,
// following only the patterns whose directories exist. visitors see each package's syntax as it loads.
func Extract(request *extractor.Request, compose func(Options) Passes, visitors ...goprogram.Visitor) (extractor.Extraction, error) {
	options, err := ReadOptions(request)
	if err != nil {
		return extractor.Extraction{}, err
	}
	absent := extractor.Extraction{Schema: Schema, Metadata: map[string]any{"ecosystem": "go", "limitations": Limitations}}
	manifest := "go.mod"
	if options.Module != "" {
		manifest = options.Module + "/go.mod"
	}
	found, err := request.SubjectExists(manifest)
	if err != nil {
		return extractor.Extraction{}, err
	}
	if !found && options.Module == "" {
		if found, err = request.SubjectExists("go.work"); err != nil {
			return extractor.Extraction{}, err
		}
	}
	if !found {
		return absent, nil
	}
	inRepository := func(relative string) string {
		if options.Module == "" {
			return relative
		}
		if relative == "." {
			return options.Module
		}
		return options.Module + "/" + strings.TrimPrefix(relative, "./")
	}
	var present []string
	for _, pattern := range options.Patterns {
		// `./pkg/...` and `./pkg` name a directory; a revision without it (before it was added) has no packages there.
		// Import paths aren't checked.
		directory := strings.TrimSuffix(pattern, "/...")
		local := directory == "." || strings.HasPrefix(directory, "./")
		if !local {
			present = append(present, pattern)
			continue
		}
		exists, err := request.SubjectExists(inRepository(directory))
		if err != nil {
			return extractor.Extraction{}, err
		}
		if exists {
			present = append(present, pattern)
		}
	}
	if len(present) == 0 {
		absent.Presence = extractor.Absent
		return absent, nil
	}
	root, err := request.Root()
	if err != nil {
		return extractor.Extraction{}, err
	}
	directory := filepath.Join(root, filepath.FromSlash(options.Module))
	analysis, err := Analyze(directory, present, visitors...)
	if err != nil {
		return extractor.Extraction{}, err
	}
	return Run(analysis, directory, options, compose(options))
}

// Main runs a composition as an extractor process: it reads the request on stdin and writes the extraction on stdout
// (see extractor.Main). The go-request-flows built-in is Main(Default); an extension passes Default with passes of its
// own, and visitors for syntax facts of its own.
func Main(compose func(Options) Passes, visitors ...goprogram.Visitor) {
	extractor.Main(func(request *extractor.Request) (extractor.Extraction, error) {
		return Extract(request, compose, visitors...)
	})
}
