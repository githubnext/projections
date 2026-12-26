package publicapi_test

import (
	"encoding/json"
	"errors"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/githubnext/projections/packages/extractors/sdk-go/extractor"
	"github.com/githubnext/projections/packages/extractors/sdk-go/publicapi"
)

// request is an extractor request for the testdata module with inputs.
func request(t *testing.T, inputs map[string]any) *extractor.Request {
	t.Helper()
	root, err := filepath.Abs(filepath.Join("testdata", "ledger"))
	if err != nil {
		t.Fatal(err)
	}
	text, err := json.Marshal(map[string]any{"protocolVersion": 0,
		"projection":   map[string]any{"id": "api", "definition": map[string]any{"inputs": inputs}},
		"repository":   map[string]any{"mode": "materialized", "root": root, "revision": map[string]any{"kind": "working-tree"}},
		"capabilities": map[string]any{"trusted": true}})
	if err != nil {
		t.Fatal(err)
	}
	parsed, err := extractor.ReadRequest(strings.NewReader(string(text)))
	if err != nil {
		t.Fatal(err)
	}
	return parsed
}

func TestAPatternsDirectoryIsCheckedCleaned(t *testing.T) {
	for _, pattern := range []string{"./exp/./...", "./exp//rebalance", "./ledgertest/../exp/..."} {
		extraction, err := publicapi.Extract(request(t, map[string]any{"patterns": []string{pattern}}), publicapi.Default)
		if err != nil {
			t.Fatalf("%s: %v", pattern, err)
		}
		if extraction.Presence != extractor.Present || !strings.Contains(entityIDs(extraction), "go:example.com/ledger/exp/rebalance.Rebalance") {
			t.Errorf("%s: %s %s", pattern, extraction.Presence, entityIDs(extraction))
		}
	}
	extraction, err := publicapi.Extract(request(t, map[string]any{"patterns": []string{"./api/./..."}}), publicapi.Default)
	if err != nil {
		t.Fatal(err)
	}
	if extraction.Presence != extractor.Absent || len(extraction.Entities) != 0 {
		t.Errorf("a missing directory: %s %s", extraction.Presence, entityIDs(extraction))
	}
}

func TestACompositionThatChangesItsOptionsDoesntChangeWhatLoads(t *testing.T) {
	var seen []string
	compose := func(options publicapi.Options) publicapi.Pipeline {
		options.Patterns[0] = "./api/..."
		return publicapi.Default(options).After(publicapi.StageFields, publicapi.Stage{Name: "mine", Run: func(api *publicapi.API) error {
			seen = api.Options.Patterns
			return nil
		}})
	}
	extraction, err := publicapi.Extract(request(t, map[string]any{"patterns": []string{"./exp/..."}}), compose)
	if err != nil {
		t.Fatal(err)
	}
	if strings.Join(seen, " ") != "./api/..." {
		t.Errorf("the stages saw %v, not the options the composition was given", seen)
	}
	if extraction.Presence != extractor.Present || !strings.Contains(entityIDs(extraction), "go:example.com/ledger/exp/rebalance.Rebalance") {
		t.Errorf("%s %s", extraction.Presence, entityIDs(extraction))
	}
}

func TestExtractChecksTheCompositionBeforeTheModuleLoads(t *testing.T) {
	root := t.TempDir()
	for name, text := range map[string]string{"go.mod": "module example.com/broken\n\ngo 1.21\n", "broken.go": "package broken\n\nfunc {\n"} {
		if err := os.WriteFile(filepath.Join(root, name), []byte(text), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	text, err := json.Marshal(map[string]any{"protocolVersion": 0,
		"projection":   map[string]any{"id": "api", "definition": map[string]any{"inputs": map[string]any{}}},
		"repository":   map[string]any{"mode": "materialized", "root": root, "revision": map[string]any{"kind": "working-tree"}},
		"capabilities": map[string]any{"trusted": true}})
	if err != nil {
		t.Fatal(err)
	}
	request, err := extractor.ReadRequest(strings.NewReader(string(text)))
	if err != nil {
		t.Fatal(err)
	}
	compose := func(options publicapi.Options) publicapi.Pipeline { return publicapi.Default(options).After("nope") }
	_, err = publicapi.Extract(request, compose)
	if err == nil || !strings.Contains(err.Error(), "a stage after `nope`, which it doesn't have") {
		t.Errorf("got %v", err)
	}
}

// An input the built-in can't read fails with its own words, shared beyond the run's log, and what was wrong as the
// first error.
func TestAModuleOutsideTheRepositoryFailsSayingWhatToSet(t *testing.T) {
	_, err := publicapi.Extract(request(t, map[string]any{"module": "../elsewhere"}), publicapi.Default)
	var failed *extractor.Failed
	if !errors.As(err, &failed) ||
		failed.Summary != "inputs.module isn't a directory inside the repository: set it to the Go module's directory, relative to the repository's root" ||
		failed.First == nil || !strings.Contains(failed.First.Message, "../elsewhere") {
		t.Errorf("got %v", err)
	}
}

func entityIDs(extraction extractor.Extraction) string {
	var ids []string
	for _, entity := range extraction.Entities {
		ids = append(ids, entity.ID)
	}
	return strings.Join(ids, " ")
}
