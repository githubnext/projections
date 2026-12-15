package publicapi_test

import (
	"encoding/json"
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

func entityIDs(extraction extractor.Extraction) string {
	var ids []string
	for _, entity := range extraction.Entities {
		ids = append(ids, entity.ID)
	}
	return strings.Join(ids, " ")
}
