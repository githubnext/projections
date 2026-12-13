// Package flowstest checks a composition of requestflows' passes the way the built-in's own conformance test does, so a
// team's extension test is a few lines: compose the convention, run it over a small synthetic module, and assert what
// it draws.
//
//	func TestTools(t *testing.T) {
//		c := flowstest.Compose(t, "testdata/service", requestflows.Options{}, compose)
//		if !c.Has("reads:tool:search->service:agent-store") {
//			t.Error(c.Added())
//		}
//	}
package flowstest

import (
	"encoding/json"
	"slices"
	"strings"
	"testing"

	"github.com/githubnext/projections/packages/extractors/sdk-go/extractor"
	"github.com/githubnext/projections/packages/extractors/sdk-go/goprogram"
	"github.com/githubnext/projections/packages/extractors/sdk-go/requestflows"
)

// Composition is a composition's extraction of a module, beside the built-in's extraction of the same module.
type Composition struct {
	extractor.Extraction
	BuiltIn extractor.Extraction
	ids     map[string]bool
}

// Compose runs the built-in (requestflows.Default) and compose over the Go module in dir (patterns from options,
// default ./...), and fails t unless the composition:
//   - keeps every item the built-in draws, unchanged, so it builds on the built-in rather than changing what it finds:
//     each entity's label, evidence and data, and each relationship's ends and data. Only what new entry points
//     legitimately change may differ: a function's kind (the role an entry point runs it in, handler for one) and the
//     functions drawn inside it (data.folds), since a function an entry point now calls is drawn on its own;
//   - draws the same extraction when run again, so it is deterministic;
//   - draws a well-formed extraction: unique IDs, and relationships between items it draws (extractor.Normalize).
//
// It returns the composition's extraction for the test's own assertions. visitors, for an extension that gathers facts
// of its own (see requestflows.Main), each make a fresh visitor for every run, since a visitor keeps what it saw.
func Compose(t testing.TB, dir string, options requestflows.Options, compose func(requestflows.Options) requestflows.Passes,
	visitors ...func() goprogram.Visitor) *Composition {
	t.Helper()
	if options.Patterns == nil {
		options.Patterns = []string{"./..."}
	}
	run := func(passes requestflows.Passes) extractor.Extraction {
		t.Helper()
		var fresh []goprogram.Visitor
		for _, visitor := range visitors {
			fresh = append(fresh, visitor())
		}
		analysis, err := requestflows.Analyze(dir, options.Patterns, fresh...)
		if err != nil {
			t.Fatalf("analyzing %s: %v", dir, err)
		}
		extraction, err := requestflows.Run(analysis, dir, options, passes)
		if err != nil {
			t.Fatalf("running the composition: %v", err)
		}
		normalized, err := extractor.Normalize(extraction)
		if err != nil {
			t.Fatalf("the composition's extraction isn't well formed: %v", err)
		}
		return normalized
	}
	c := &Composition{BuiltIn: run(requestflows.Default(options)), Extraction: run(compose(options)), ids: map[string]bool{}}
	for _, id := range ids(c.Extraction) {
		c.ids[id] = true
	}
	for _, id := range ids(c.BuiltIn) {
		if !c.ids[id] {
			t.Errorf("the composition lost %s, which the built-in draws: compose on top of requestflows.Default rather than changing it", id)
		}
	}
	for _, problem := range changed(c.BuiltIn, c.Extraction) {
		t.Error(problem)
	}
	if again := run(compose(options)); !equal(t, again, c.Extraction) {
		t.Error("the composition drew a different extraction when run again: keep every pass deterministic (sort what you range over a map)")
	}
	ends := map[string]bool{}
	for _, entity := range c.Entities {
		ends[entity.ID] = true
	}
	for _, relationship := range c.Relationships {
		for _, end := range []string{relationship.From, relationship.To} {
			if !ends[end] {
				t.Errorf("%s relates %s, which the composition doesn't draw", relationship.ID, end)
			}
		}
	}
	return c
}

// changed says how the composition changed the items it shares with the built-in, beyond a function's role and folds.
func changed(builtIn, composed extractor.Extraction) []string {
	var problems []string
	entities := map[string]extractor.Entity{}
	for _, entity := range composed.Entities {
		entities[entity.ID] = entity
	}
	for _, before := range builtIn.Entities {
		after, ok := entities[before.ID]
		if !ok {
			continue
		}
		if after.Label != before.Label || !jsonEqual(after.Evidence, before.Evidence) || !jsonEqual(withoutFolds(after.Data), withoutFolds(before.Data)) {
			problems = append(problems, "the composition changed the built-in's "+before.ID+": add items of your own rather than changing its")
		}
		function := strings.HasPrefix(before.ID, "func:")
		if after.Kind != before.Kind && !function {
			problems = append(problems, "the composition changed the kind of the built-in's "+before.ID)
		}
	}
	relationships := map[string]extractor.Relationship{}
	for _, relationship := range composed.Relationships {
		relationships[relationship.ID] = relationship
	}
	for _, before := range builtIn.Relationships {
		after, ok := relationships[before.ID]
		if !ok {
			continue
		}
		if after.Kind != before.Kind || after.From != before.From || after.To != before.To || !jsonEqual(after.Data, before.Data) {
			problems = append(problems, "the composition changed the built-in's "+before.ID+": add relationships of your own rather than changing its")
		}
	}
	return problems
}

// withoutFolds is data without the functions drawn inside the function (data.folds), which new entry points change.
func withoutFolds(data map[string]any) map[string]any {
	out := map[string]any{}
	for key, value := range data {
		if key != "folds" {
			out[key] = value
		}
	}
	return out
}

// jsonEqual reports whether a and b encode identically.
func jsonEqual(a, b any) bool {
	left, errLeft := json.Marshal(a)
	right, errRight := json.Marshal(b)
	return errLeft == nil && errRight == nil && string(left) == string(right)
}

// Has reports whether the composition draws an entity or relationship with id.
func (c *Composition) Has(id string) bool { return c.ids[id] }

// Added are the IDs of the items the composition draws that the built-in doesn't, sorted.
func (c *Composition) Added() []string {
	builtIn := map[string]bool{}
	for _, id := range ids(c.BuiltIn) {
		builtIn[id] = true
	}
	var out []string
	for _, id := range ids(c.Extraction) {
		if !builtIn[id] {
			out = append(out, id)
		}
	}
	slices.Sort(out)
	return out
}

// Entity is the entity the composition draws with id.
func (c *Composition) Entity(id string) (extractor.Entity, bool) {
	i := slices.IndexFunc(c.Entities, func(e extractor.Entity) bool { return e.ID == id })
	if i < 0 {
		return extractor.Entity{}, false
	}
	return c.Entities[i], true
}

// Relationship is the relationship the composition draws with id.
func (c *Composition) Relationship(id string) (extractor.Relationship, bool) {
	i := slices.IndexFunc(c.Relationships, func(r extractor.Relationship) bool { return r.ID == id })
	if i < 0 {
		return extractor.Relationship{}, false
	}
	return c.Relationships[i], true
}

func ids(e extractor.Extraction) []string {
	var out []string
	for _, entity := range e.Entities {
		out = append(out, entity.ID)
	}
	for _, relationship := range e.Relationships {
		out = append(out, relationship.ID)
	}
	return out
}

// equal reports whether two extractions encode identically.
func equal(t testing.TB, a, b extractor.Extraction) bool {
	t.Helper()
	left, err := json.Marshal(a)
	if err != nil {
		t.Fatal(err)
	}
	right, err := json.Marshal(b)
	if err != nil {
		t.Fatal(err)
	}
	return string(left) == string(right)
}
