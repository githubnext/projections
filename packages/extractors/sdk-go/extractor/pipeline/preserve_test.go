package pipeline

import (
	"encoding/json"
	"math"
	"math/big"
	"strings"
	"testing"

	"github.com/githubnext/projections/packages/extractors/sdk-go/extractor"
)

func service(id string, data map[string]any) extractor.Entity {
	return extractor.Entity{ID: id, Kind: "service", Label: id, Data: data}
}

func TestPreserveRejectsABuiltInWithADanglingRelationship(t *testing.T) {
	builtIn := func() (extractor.Extraction, error) {
		return extractor.Extraction{
			Entities:      []extractor.Entity{service("api", nil)},
			Relationships: []extractor.Relationship{{ID: "calls:api->db", Kind: "calls", From: "api", To: "db"}},
		}, nil
	}
	extend := func() (extractor.Extraction, error) {
		e, _ := builtIn()
		e.Entities = append(e.Entities, service("db", nil))
		return e, nil
	}
	_, err := Preserve(builtIn, extend, nil)
	if err == nil || !strings.Contains(err.Error(), "calls:api->db") {
		t.Fatalf("Preserve = %v, want the built-in's dangling relationship", err)
	}
}

func TestPreserveComparesWithTheBuiltInAsItWas(t *testing.T) {
	shared := map[string]any{"owner": "payments"}
	builtIn := func() (extractor.Extraction, error) {
		return extractor.Extraction{Entities: []extractor.Entity{service("api", shared)}}, nil
	}
	extend := func() (extractor.Extraction, error) {
		shared["owner"] = "billing"
		return extractor.Extraction{Entities: []extractor.Entity{service("api", shared)}}, nil
	}
	sameKind := func(before, after any) bool {
		was, now := before.(extractor.Entity), after.(extractor.Entity)
		return was.Kind == now.Kind && was.Data["owner"] == now.Data["owner"]
	}
	_, err := Preserve(builtIn, extend, sameKind)
	if err == nil || err.Error() != say(messageExtensionChangedItem, "id", "api") {
		t.Fatalf("Preserve = %v, want the changed item", err)
	}
}

func TestPreserveRejectsAnAddedItemWithNoCanonicalJSON(t *testing.T) {
	builtIn := func() (extractor.Extraction, error) { return extractor.Extraction{}, nil }
	extend := func() (extractor.Extraction, error) {
		return extractor.Extraction{Entities: []extractor.Entity{service("api", map[string]any{"load": math.NaN()})}}, nil
	}
	if _, err := Preserve(builtIn, extend, nil); err == nil {
		t.Fatal("Preserve accepted an extension whose item has no canonical JSON")
	}
}

func TestPreserveKeepsEachValuesGoType(t *testing.T) {
	builtIn := func() (extractor.Extraction, error) {
		return extractor.Extraction{
			Entities: []extractor.Entity{service("api", map[string]any{"tags": []string{"public"}})},
			Metadata: map[string]any{"reaches": map[string]any{"api": []string{"SQL database"}}},
		}, nil
	}
	found, err := Preserve(builtIn, builtIn, nil)
	if err != nil {
		t.Fatal(err)
	}
	for _, e := range []extractor.Extraction{found.BuiltIn, found.Extraction} {
		if tags, ok := e.Entities[0].Data["tags"].([]string); !ok || tags[0] != "public" {
			t.Errorf("tags are %#v", e.Entities[0].Data["tags"])
		}
		reaches, _ := e.Metadata["reaches"].(map[string]any)
		if got, ok := reaches["api"].([]string); !ok || got[0] != "SQL database" {
			t.Errorf("reaches are %#v", e.Metadata["reaches"])
		}
	}
}

func TestPreserveRejectsAPreviousIDOneItemClaimsTwice(t *testing.T) {
	builtIn := func() (extractor.Extraction, error) { return extractor.Extraction{}, nil }
	extend := func() (extractor.Extraction, error) {
		entity := service("api", nil)
		entity.PreviousIDs = []string{"old", "old"}
		return extractor.Extraction{Entities: []extractor.Entity{entity}}, nil
	}
	if _, err := Preserve(builtIn, extend, nil); err == nil || err.Error() != say(messageExtensionAmbiguousPreviousId, "id", `"old"`) {
		t.Fatalf("Preserve = %v, want the ambiguous previous ID", err)
	}
}

func TestPreserveDetachesValuesWithUnexportedState(t *testing.T) {
	amount := big.NewInt(123)
	builtIn := func() (extractor.Extraction, error) {
		return extractor.Extraction{Entities: []extractor.Entity{service("api", map[string]any{"amount": amount})}}, nil
	}
	extend := func() (extractor.Extraction, error) {
		amount.SetInt64(456)
		return extractor.Extraction{Entities: []extractor.Entity{service("api", map[string]any{"amount": amount})}}, nil
	}
	sameEntity := func(before, after any) bool {
		return before.(extractor.Entity).Data["amount"].(*big.Int).Cmp(after.(extractor.Entity).Data["amount"].(*big.Int)) == 0
	}
	if _, err := Preserve(builtIn, extend, sameEntity); err == nil || err.Error() != say(messageExtensionChangedItem, "id", "api") {
		t.Fatalf("Preserve = %v, want the changed item", err)
	}
}

type node struct {
	Name   string
	Parent *node `json:"-"`
}

func TestPreserveCopiesACycleJSONDoesNotSee(t *testing.T) {
	builtIn := func() (extractor.Extraction, error) {
		root := &node{Name: "root"}
		root.Parent = root
		return extractor.Extraction{Entities: []extractor.Entity{service("api", map[string]any{"node": root})}}, nil
	}
	found, err := Preserve(builtIn, builtIn, nil)
	if err != nil {
		t.Fatal(err)
	}
	copied := found.BuiltIn.Entities[0].Data["node"].(*node)
	if copied.Parent != copied {
		t.Errorf("the copy's cycle is %p, not %p", copied.Parent, copied)
	}
}

// money has unexported state and a marshaler with no matching decoder.
type money struct{ cents int }

func (m money) MarshalJSON() ([]byte, error) { return json.Marshal(map[string]int{"cents": m.cents}) }

type label struct{ text string }

func (l label) MarshalJSON() ([]byte, error) { return json.Marshal(l.text) }

func TestPreserveKeepsValuesWhoseJSONDoesNotReadBack(t *testing.T) {
	builtIn := func() (extractor.Extraction, error) {
		data := map[string]any{"price": money{cents: 100}, "label": label{text: "api"}}
		return extractor.Extraction{Entities: []extractor.Entity{service("api", data)}}, nil
	}
	found, err := Preserve(builtIn, builtIn, nil)
	if err != nil {
		t.Fatal(err)
	}
	if price := found.BuiltIn.Entities[0].Data["price"].(money); price.cents != 100 {
		t.Errorf("the price is %d cents", price.cents)
	}
}

// tally has unexported mutable state and a marshaler with no matching decoder.
type tally struct{ counts map[string]int }

func (t tally) MarshalJSON() ([]byte, error) { return json.Marshal(t.counts) }

func TestPreserveRefusesAnEquivalentAValueItCannotDetach(t *testing.T) {
	counts := map[string]int{"calls": 1}
	builtIn := func() (extractor.Extraction, error) {
		return extractor.Extraction{Entities: []extractor.Entity{service("api", map[string]any{"tally": tally{counts}})}}, nil
	}
	extend := func() (extractor.Extraction, error) {
		counts["calls"] = 2
		return extractor.Extraction{Entities: []extractor.Entity{service("api", map[string]any{"tally": tally{counts}})}}, nil
	}
	accepting := func(before, after any) bool { return true }
	if _, err := Preserve(builtIn, extend, accepting); err == nil || !strings.Contains(err.Error(), "can't compare") {
		t.Fatalf("Preserve = %v, want it to refuse the comparison", err)
	}
}

type ref *node

type key struct{ Name *string }

func (k key) MarshalText() ([]byte, error) { return []byte(*k.Name), nil }

func TestPreserveCopiesMapKeysAndKeepsNamedPointerTypes(t *testing.T) {
	name := "api"
	builtIn := func() (extractor.Extraction, error) {
		data := map[string]any{"ref": ref(&node{Name: "root"}), "owners": map[key]int{{Name: &name}: 1}}
		return extractor.Extraction{Entities: []extractor.Entity{service("api", data)}}, nil
	}
	extend := func() (extractor.Extraction, error) {
		e, _ := builtIn()
		name = "billing"
		return e, nil
	}
	sameRef := func(before, after any) bool {
		_ = before.(extractor.Entity).Data["ref"].(ref)
		return true
	}
	found, err := Preserve(builtIn, extend, sameRef)
	if err != nil {
		t.Fatal(err)
	}
	for owner := range found.BuiltIn.Entities[0].Data["owners"].(map[key]int) {
		if *owner.Name != "api" {
			t.Errorf("the built-in's key is now %s", *owner.Name)
		}
	}
}

func TestPreserveRejectsAConfidenceTheSchemaLacks(t *testing.T) {
	builtIn := func() (extractor.Extraction, error) { return extractor.Extraction{}, nil }
	extend := func() (extractor.Extraction, error) {
		entity := service("api", nil)
		entity.Confidence = "bogus"
		return extractor.Extraction{Entities: []extractor.Entity{entity}}, nil
	}
	if _, err := Preserve(builtIn, extend, nil); err == nil || !strings.Contains(err.Error(), `"bogus"`) {
		t.Fatalf("Preserve = %v, want the unknown confidence", err)
	}
}

func TestPreserveRejectsEvidenceAtLineZero(t *testing.T) {
	builtIn := func() (extractor.Extraction, error) { return extractor.Extraction{}, nil }
	extend := func() (extractor.Extraction, error) {
		entity := service("api", nil)
		entity.Evidence = []extractor.Evidence{{Kind: "file", Source: "api.go", Location: &extractor.Location{Line: 0}}}
		return extractor.Extraction{Entities: []extractor.Entity{entity}}, nil
	}
	if _, err := Preserve(builtIn, extend, nil); err == nil || !strings.Contains(err.Error(), "line 0") {
		t.Fatalf("Preserve = %v, want the evidence at line 0", err)
	}
}

// counter marshals what a function reads, state no copy can detach.
type counter struct{ Read func() int }

func (c counter) MarshalJSON() ([]byte, error) { return json.Marshal(c.Read()) }

func TestPreserveRefusesAnEquivalentAValueReadThroughAFunction(t *testing.T) {
	calls := 1
	builtIn := func() (extractor.Extraction, error) {
		return extractor.Extraction{Entities: []extractor.Entity{service("api", map[string]any{"calls": counter{func() int { return calls }}})}}, nil
	}
	extend := func() (extractor.Extraction, error) {
		calls = 2
		return builtIn()
	}
	accepting := func(before, after any) bool { return true }
	if _, err := Preserve(builtIn, extend, accepting); err == nil || !strings.Contains(err.Error(), "can't compare") {
		t.Fatalf("Preserve = %v, want it to refuse the comparison", err)
	}
}

// partial has an exported field, unexported state, and a pointer-only marshaler that hides both.
type partial struct {
	N    int
	note string
}

func (p *partial) MarshalJSON() ([]byte, error) { return []byte("{}"), nil }

func TestPreserveKeepsExportedFieldsAMarshalerHides(t *testing.T) {
	builtIn := func() (extractor.Extraction, error) {
		return extractor.Extraction{Entities: []extractor.Entity{service("api", map[string]any{"p": &partial{N: 1, note: "x"}})}}, nil
	}
	found, err := Preserve(builtIn, builtIn, nil)
	if err != nil {
		t.Fatal(err)
	}
	if copied := found.BuiltIn.Entities[0].Data["p"].(*partial); copied.N != 1 || copied.note != "x" {
		t.Errorf("the copy is %+v", *copied)
	}
}

func TestPreserveRejectsABlankPreviousID(t *testing.T) {
	builtIn := func() (extractor.Extraction, error) { return extractor.Extraction{}, nil }
	extend := func() (extractor.Extraction, error) {
		entity := service("api", nil)
		entity.PreviousIDs = []string{" "}
		return extractor.Extraction{Entities: []extractor.Entity{entity}}, nil
	}
	if _, err := Preserve(builtIn, extend, nil); err == nil || !strings.Contains(err.Error(), "blank") {
		t.Fatalf("Preserve = %v, want the blank previous ID", err)
	}
}

func TestPreserveComparesTheExtensionsFirstRunAsItDrewIt(t *testing.T) {
	shared := map[string]int{"calls": 1}
	builtIn := func() (extractor.Extraction, error) {
		return extractor.Extraction{Entities: []extractor.Entity{service("api", map[string]any{"tally": tally{shared}})}}, nil
	}
	runs := 0
	extend := func() (extractor.Extraction, error) {
		runs++
		if runs == 1 {
			shared["calls"] = 2
			return extractor.Extraction{Entities: []extractor.Entity{service("api", map[string]any{"tally": tally{shared}})}}, nil
		}
		// The second run draws the same, and sets the first run's shared tally back to the built-in's.
		shared["calls"] = 1
		return extractor.Extraction{Entities: []extractor.Entity{service("api", map[string]any{"tally": tally{map[string]int{"calls": 2}}})}}, nil
	}
	if _, err := Preserve(builtIn, extend, nil); err == nil || err.Error() != say(messageExtensionChangedItem, "id", "api") {
		t.Fatalf("Preserve = %v, want the changed item", err)
	}
}

func TestAnEmptyCompositionNamesNoStages(t *testing.T) {
	if names := (Pipeline[int]{}).Names(); names == nil || len(names) != 0 {
		t.Fatalf("Names = %#v, want an empty list", names)
	}
}
