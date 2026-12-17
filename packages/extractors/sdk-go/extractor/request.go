package extractor

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"os"
	"strings"
)

// Request is the extractor request the runner sends on stdin: the protocol's JSON object, with accessors for what
// extractors usually read. Its fields are the protocol's; the accessors answer for those a request may leave out.
type Request struct {
	// ProtocolVersion is the extractor protocol's version: always [ProtocolVersion] in a request ReadRequest returns.
	ProtocolVersion int `json:"protocolVersion"`
	// Projection is the projection's ID and definition.
	Projection Projection `json:"projection"`
	// Repository is where the examined revision is and what it is.
	Repository Repository `json:"repository"`
	// Capabilities are whether the run is trusted and may use the network.
	Capabilities Capabilities `json:"capabilities"`
	// Upstream holds the upstream built-in extractions the definition names, by name; nil, which reads as empty,
	// when it names none.
	Upstream map[string]Extraction `json:"upstream,omitempty"`
	// Generations is the generation store's snapshot, when it holds values to reuse; see [LoadGenerations].
	Generations *GenerationSnapshot `json:"generations,omitempty"`
	// Cache is the custom extractor's own cache directory for its projection; see [Request.CacheDirectory].
	Cache *ExtractorCache `json:"cache,omitempty"`

	files    []string
	subject  subject
	warnings []Diagnostic
}

// Projection is the request's projection: its ID and its definition, as the definition file holds it.
type Projection struct {
	// ID is the projection's ID.
	ID string `json:"id"`
	// Definition is the projection's definition, its numbers json.Number; see [Request.Inputs] and
	// [Request.DecodeInputs].
	Definition map[string]any `json:"definition"`
}

// Repository says where the examined revision is and what it is.
type Repository struct {
	// Mode is how the revision is given: in-place, workspace, materialized or git-objects.
	Mode string `json:"mode"`
	// Root is the directory holding the examined revision; empty in git-objects mode.
	Root string `json:"root,omitempty"`
	// Git is the Git directory and examined tree, in git-objects mode.
	Git *GitObjects `json:"git,omitempty"`
	// Revision is the examined revision.
	Revision Revision `json:"revision"`
	// Project is the definition's project, relative to Root and /-separated; empty for the repository's root.
	Project string `json:"project,omitempty"`
	// Checkout is where the repository's dependencies are installed for this run, if anywhere.
	Checkout string `json:"checkout,omitempty"`
	// Scope is the scope the runner enforces, repository-relative; nil when there is none.
	Scope []string `json:"scope,omitempty"`
	// BuildOutputs are the files the definition's execution.buildOutputs matched, repository-relative: build output
	// the revision doesn't track, which [Request.Files] lists with the revision's own files.
	BuildOutputs []string `json:"buildOutputs,omitempty"`
	// Files names the runner's list of the revision's own files, taken before any prepare step ran; see
	// [Request.Files]. Nil in git-objects mode and from runners that don't list them.
	Files *FileList `json:"files,omitempty"`
}

// FileList names a list of the examined revision's own files.
type FileList struct {
	// File is a read-only JSON file holding an array of repository-relative, /-separated paths in byte order.
	File string `json:"file"`
}

// GitObjects is the Git directory and examined tree of a revision given as Git objects.
type GitObjects struct {
	// Directory is the Git directory.
	Directory string `json:"directory"`
	// Tree is the examined tree's object ID.
	Tree string `json:"tree"`
}

// Revision is the examined revision: a commit, or the working tree.
type Revision struct {
	// Kind is commit or working-tree.
	Kind string `json:"kind"`
	// Ref is the revision as it was named, such as HEAD or a branch.
	Ref string `json:"ref"`
	// Commit is the commit's object ID; for the working tree, the commit it is based on.
	Commit string `json:"commit"`
	// Dirty is whether the working tree differs from Commit.
	Dirty bool `json:"dirty"`
}

// Capabilities are what the run may do.
type Capabilities struct {
	// Trusted is whether the run is trusted (--trust).
	Trusted bool `json:"trusted"`
	// Network is whether the run may use the network.
	Network bool `json:"network"`
}

// GenerationSnapshot names the generation store's snapshot.
type GenerationSnapshot struct {
	// File is a read-only JSON Lines file of {path, basis, value}; [LoadGenerations] reads it.
	File string `json:"file"`
}

// ExtractorCache names a custom extractor's own cache directory.
type ExtractorCache struct {
	// Directory is the directory, also named in PROJECTIONS_EXTRACTOR_CACHE.
	Directory string `json:"directory"`
}

// ReadRequest reads the extractor request from r (os.Stdin in an extractor), failing with a clear message when there is none (r is a
// terminal), it isn't a JSON object or it speaks another protocol version.
func ReadRequest(r io.Reader) (*Request, error) {
	if file, ok := r.(*os.File); ok {
		if info, err := file.Stat(); err == nil && info.Mode()&os.ModeCharDevice != 0 {
			return nil, errors.New("No extractor request on stdin. Projections sends one when it runs this extractor " +
				"(projections show -p <id> --trust); to run it by hand, pipe a request in")
		}
	}
	text, err := io.ReadAll(r)
	if err != nil {
		return nil, fmt.Errorf("The extractor request on stdin could not be read: %w", err)
	}
	decoder := json.NewDecoder(bytes.NewReader(text))
	decoder.UseNumber()
	var value any
	err = decoder.Decode(&value)
	if err == nil && decoder.More() {
		err = errors.New("more than one JSON value")
	}
	if err != nil {
		return nil, fmt.Errorf("The extractor request on stdin is not JSON: %w", err)
	}
	object, ok := value.(map[string]any)
	if !ok {
		return nil, errors.New("The extractor request on stdin is not a JSON object")
	}
	version, present := object["protocolVersion"]
	if number, isNumber := version.(json.Number); !isNumber || !isZero(number) {
		described := "no protocolVersion"
		if present {
			described = "protocolVersion " + quoted(version)
		}
		return nil, fmt.Errorf("The extractor request has %s; this module speaks %d. Use the module of the Projections "+
			"that runs the extractor", described, ProtocolVersion)
	}
	var request Request
	if err := decodeNumbers(text, &request); err != nil {
		return nil, fmt.Errorf("The extractor request on stdin doesn't match the protocol: %w", err)
	}
	return &request, nil
}

func isZero(number json.Number) bool {
	f, err := number.Float64()
	return err == nil && f == ProtocolVersion
}

// Project is the definition's project, relative to the repository's root and /-separated; "" for the root.
func (r *Request) Project() string {
	return r.Repository.Project
}

// RepositoryRoot is the examined revision's root directory, Repository.Root. A request in git-objects mode has
// none, which is an error.
func (r *Request) RepositoryRoot() (string, error) {
	if r.Repository.Root == "" {
		return "", errors.New("This request has no repository.root, so the extractor can't read the examined revision")
	}
	return r.Repository.Root, nil
}

// Root is the project's directory in the examined revision: read its files here, and give evidence relative to it.
func (r *Request) Root() (string, error) {
	root, err := r.RepositoryRoot()
	if err != nil {
		return "", err
	}
	return within(root, r.Project()), nil
}

// Checkout is the project's directory where its dependencies (node_modules, a virtualenv, a module cache) are
// installed, and whether there is one.
func (r *Request) Checkout() (string, bool) {
	if r.Repository.Checkout == "" {
		return "", false
	}
	return within(r.Repository.Checkout, r.Project()), true
}

// CacheDirectory is the custom extractor's own cache directory for its projection, and whether there is one: kept
// across runs and revisions for what it builds and downloads, never its extractions. There is none for a built-in or
// under container isolation.
func (r *Request) CacheDirectory() (string, bool) {
	if r.Cache == nil || r.Cache.Directory == "" {
		return "", false
	}
	return r.Cache.Directory, true
}

// ID is the projection's ID.
func (r *Request) ID() string {
	return r.Projection.ID
}

// Definition is the projection's definition, never nil.
func (r *Request) Definition() map[string]any {
	if r.Projection.Definition == nil {
		return map[string]any{}
	}
	return r.Projection.Definition
}

// Inputs is the definition's inputs, never nil. Their numbers are json.Number, as written; [Request.DecodeInputs]
// decodes them into your own types.
func (r *Request) Inputs() map[string]any {
	if inputs, ok := r.Projection.Definition["inputs"].(map[string]any); ok {
		return inputs
	}
	return map[string]any{}
}

// DecodeInputs decodes the definition's inputs into v, a pointer to a struct or map, as encoding/json does.
func (r *Request) DecodeInputs(v any) error {
	text, err := json.Marshal(r.Inputs())
	if err != nil {
		return err
	}
	if err := json.Unmarshal(text, v); err != nil {
		return fmt.Errorf("The definition's inputs don't fit %T: %w", v, err)
	}
	return nil
}

// Trusted is whether the run is trusted (--trust): call it before running repository code or ecosystem tools.
func (r *Request) Trusted() bool {
	return r.Capabilities.Trusted
}

// within is the project's directory under directory, as Python's os.path.join makes it, so every helper agrees.
func within(directory, project string) string {
	if project == "" {
		return directory
	}
	separator := string(os.PathSeparator)
	joined := strings.ReplaceAll(project, "/", separator)
	if strings.HasSuffix(directory, "/") || strings.HasSuffix(directory, separator) {
		return directory + joined
	}
	return directory + separator + joined
}
