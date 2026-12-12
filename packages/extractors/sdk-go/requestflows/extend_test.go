package requestflows_test

// The extension conformance test (docs/design/decomposable-built-ins.md): a team's convention composed on top of the
// built-in's default composition, through the public API alone, without changing the built-in. Its pass is the example
// README.md's "Extending" section shows.

import (
	"go/types"
	"path/filepath"
	"slices"
	"testing"

	"github.com/githubnext/projections/packages/extractors/sdk-go/extractor"
	"github.com/githubnext/projections/packages/extractors/sdk-go/requestflows"
)

// toolsPass is a team's convention: each constant a capability predicate lists is a tool, an entry point that runs
// what the dispatcher's case for it calls, and the predicate that lists it says whether it reads or writes the
// agent's store.
func toolsPass() requestflows.Pass {
	capabilities := map[string]string{"tools.ReadOnly": "reads", "tools.Writes": "writes"}
	const store = "sink:service:agent-store"
	return requestflows.Pass{Name: "tools", Run: func(flow *requestflows.Flow) error {
		tools := map[string]*requestflows.Entry{}
		entry := func(name string) *requestflows.Entry {
			if tools[name] == nil {
				tools[name] = &requestflows.Entry{ID: "tool:" + name, Kind: "tool", Label: name}
				flow.Entries = append(flow.Entries, tools[name])
			}
			return tools[name]
		}
		for _, predicate := range []string{"tools.ReadOnly", "tools.Writes"} {
			for _, test := range flow.Facts().TestsIn(flow.Lookup(predicate)) {
				for _, value := range test.Values {
					entry(value.Text)
					flow.Graph.Entity(&extractor.Entity{ID: store, Kind: "service", Label: "Agent store"})
					flow.Graph.Relate(capabilities[predicate], "tool:"+value.Text, store, nil)
				}
			}
		}
		for _, test := range flow.Facts().TestsIn(flow.Lookup("server.(*Server).Run")) {
			for _, value := range test.Values {
				for _, fn := range test.Calls {
					entry(value.Text).Steps = append(entry(value.Text).Steps, requestflows.Step{Role: "handler", Func: fn})
				}
			}
		}
		return nil
	}}
}

func TestATeamsConventionComposesOnTheDefault(t *testing.T) {
	dir := filepath.Join("testdata", "tools")
	analysis, err := requestflows.Analyze(dir, []string{"./..."})
	if err != nil {
		t.Fatal(err)
	}
	options := requestflows.Options{Patterns: []string{"./..."}}
	builtIn, err := requestflows.Run(analysis, dir, options, requestflows.Default(options))
	if err != nil {
		t.Fatal(err)
	}
	analysis, err = requestflows.Analyze(dir, []string{"./..."})
	if err != nil {
		t.Fatal(err)
	}
	extended, err := requestflows.Run(analysis, dir, options, requestflows.Default(options).Before(requestflows.PassReach, toolsPass()))
	if err != nil {
		t.Fatal(err)
	}
	ids := func(e extractor.Extraction) []string {
		var out []string
		for _, entity := range e.Entities {
			out = append(out, entity.ID)
		}
		for _, relationship := range e.Relationships {
			out = append(out, relationship.ID)
		}
		return out
	}
	// The built-in's items are all still there: the convention only adds.
	for _, id := range ids(builtIn) {
		if !slices.Contains(ids(extended), id) {
			t.Errorf("the extension lost the built-in's %s", id)
		}
	}
	for _, id := range []string{
		"route:GET /health",
		// The tools, and what they may do by the predicate that lists them, though no call says so.
		"tool:search", "tool:publish", "tool:status", "tool:archive",
		"reads:tool:search->sink:service:agent-store",
		"writes:tool:publish->sink:service:agent-store",
		// The dispatcher's case is followed through the built-in's own reach and capabilities.
		`calls:tool:publish->func:(*example.com/tools/server.Server).publish`,
		`writes:func:(*example.com/tools/server.Server).publish->sink:database:sql-database`,
		`reads:func:(*example.com/tools/server.Server).search->sink:database:sql-database`,
	} {
		if !slices.Contains(ids(extended), id) {
			t.Errorf("missing %s in %v", id, ids(extended))
		}
	}
	reaches := extended.Metadata["reaches"].(map[string]any)
	if got := reaches["tool:publish"]; !slices.Equal(got.([]string), []string{"SQL database"}) {
		t.Errorf("tool:publish reaches %v", got)
	}
}

func TestPassesComposeByName(t *testing.T) {
	names := func(passes requestflows.Passes) []string {
		var out []string
		for _, pass := range passes {
			out = append(out, pass.Name)
		}
		return out
	}
	extra := requestflows.Pass{Name: "extra"}
	defaults := requestflows.Default(requestflows.Options{})
	want := []string{"flag-checks", "flags", "routes", "extra", "reach", "capabilities", "route-groups", "detail"}
	if got := names(defaults.Before(requestflows.PassReach, extra)); !slices.Equal(got, want) {
		t.Errorf("Before: %v", got)
	}
	want = []string{"flag-checks", "flags", "routes", "reach", "capabilities", "route-groups", "detail", "extra"}
	if got := names(defaults.After(requestflows.PassDetail, extra)); !slices.Equal(got, want) {
		t.Errorf("After: %v", got)
	}
	if got := names(defaults.Replace(requestflows.PassRouteGroups, extra)); got[5] != "extra" || len(got) != len(defaults) {
		t.Errorf("Replace: %v", got)
	}
	if got := names(defaults.Without(requestflows.PassRouteGroups)); slices.Contains(got, requestflows.PassRouteGroups) {
		t.Errorf("Without: %v", got)
	}
	// Composing never changes the default it starts from.
	if got := names(defaults); !slices.Equal(got, []string{"flag-checks", "flags", "routes", "reach", "capabilities", "route-groups", "detail"}) {
		t.Errorf("Default changed: %v", got)
	}
}

func TestBoundaryReachIsOptInAndDeclaredByTheConvention(t *testing.T) {
	dir := filepath.Join("testdata", "tools")
	options := requestflows.Options{Patterns: []string{"./..."}}
	// A convention's own system: anything in the tools package is the tool registry, which a call only reads.
	classify := func(caller, callee *types.Func) (requestflows.Verdict, requestflows.Boundary) {
		if callee.Pkg().Path() == "example.com/tools/tools" {
			return requestflows.Cross, requestflows.Boundary{System: "Tool registry"}
		}
		return requestflows.Follow, requestflows.Boundary{}
	}
	passes := requestflows.Default(options).
		Before(requestflows.PassReach, toolsPass()).
		After(requestflows.PassReach, requestflows.BoundaryReach(classify))
	analysis, err := requestflows.Analyze(dir, []string{"./..."})
	if err != nil {
		t.Fatal(err)
	}
	extraction, err := requestflows.Run(analysis, dir, options, passes)
	if err != nil {
		t.Fatal(err)
	}
	reaches := map[string]extractor.Relationship{}
	for _, relationship := range extraction.Relationships {
		if relationship.Kind == "reaches" {
			reaches[relationship.ID] = relationship
		}
	}
	publish, ok := reaches["reaches:tool:publish->boundary:sql-database:write"]
	if !ok || len(reaches) != 2 {
		t.Fatalf("reaches: %v", reaches)
	}
	if publish.Data["via"] != "Server.publish" || !slices.Equal(publish.Data["path"].([]string), []string{"Server.publish"}) {
		t.Errorf("publish reaches through %v", publish.Data)
	}
	if _, ok := reaches["reaches:tool:search->boundary:sql-database:call"]; !ok {
		t.Errorf("search: %v", reaches)
	}
	if len(extraction.Volatile) != 2 {
		t.Errorf("the explanation isn't volatile: %v", extraction.Volatile)
	}
	// The built-in alone draws no boundary reach.
	analysis, err = requestflows.Analyze(dir, []string{"./..."})
	if err != nil {
		t.Fatal(err)
	}
	builtIn, err := requestflows.Run(analysis, dir, options, requestflows.Default(options))
	if err != nil {
		t.Fatal(err)
	}
	for _, relationship := range builtIn.Relationships {
		if relationship.Kind == "reaches" {
			t.Errorf("the built-in drew %s", relationship.ID)
		}
	}
	if builtIn.Volatile != nil {
		t.Errorf("the built-in declared %v", builtIn.Volatile)
	}
}
