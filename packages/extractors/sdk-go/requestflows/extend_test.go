package requestflows_test

// The extension conformance test (docs/design/built-ins-from-public-parts.md): a team's convention composed on top of the
// built-in's default composition, through the public API alone, without changing the built-in. Its stage is the example
// README.md's "Extending" section shows.

import (
	"go/types"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/githubnext/projections/packages/extractors/sdk-go/requestflows"
	"github.com/githubnext/projections/packages/extractors/sdk-go/requestflows/flowstest"
)

// tool is the data of a tool's entry point, and capability of what a predicate says it may do: typed, as an extension
// writes them.
type tool struct {
	Tool string `json:"tool"`
}

type capability struct {
	Predicate string `json:"predicate"`
}

// tools is the namespace of the convention's entry points.
const tools requestflows.Namespace = "tool"

// toolsPass is a team's convention: each constant a capability predicate lists is a tool, and the predicate that
// lists it says whether it reads or writes the agent's store, and a branch the predicate guards runs for each tool it
// lists. The dispatcher's cases, those testing the Name field of a tools.Call, say what each tool runs.
func toolsPass() requestflows.Stage {
	predicates := []struct{ name, access string }{{"tools.ReadOnly", "reads"}, {"tools.Writes", "writes"}}
	return requestflows.Stage{Name: "tools", Run: func(cx *requestflows.Context) error {
		store := requestflows.Node[requestflows.NoData]{ID: "service:agent-store", Kind: "service", Label: "Agent store"}
		if err := requestflows.Draw(cx.Graph, store); err != nil {
			return err
		}
		name, err := cx.Field("tools.Call", "Name")
		if err != nil {
			return err
		}
		for _, predicate := range predicates {
			fn, err := cx.Function(predicate.name)
			if err != nil {
				return err
			}
			for _, test := range cx.Facts().TestsIn(fn) {
				for _, value := range test.Values {
					entry, err := cx.AddEntry(tools, value.Text, value.Text, tool{Tool: value.Text})
					if err != nil {
						return err
					}
					for _, guard := range cx.Facts().Guards {
						if guard.Predicate == fn && !guard.Negated && guard.Argument.Field() == name {
							for _, call := range guard.Calls {
								entry.Runs(call)
							}
						}
					}
					edge := requestflows.Edge[capability]{Kind: predicate.access, From: entry.ID, To: store.ID, Data: capability{predicate.name}}
					if err := requestflows.Connect(cx.Graph, edge); err != nil {
						return err
					}
				}
			}
		}
		return nil
	}}
}

// compose is the convention on top of the built-in: tools, and what each runs by its dispatch.
func compose(options requestflows.Options) requestflows.Pipeline {
	return requestflows.Default(options).Before(requestflows.StageReach,
		toolsPass(),
		requestflows.Dispatch(tools, requestflows.ByField("tools.Call", "Name")),
		requestflows.Background("background"),
	)
}

func TestATeamsConventionComposesOnTheDefault(t *testing.T) {
	c := flowstest.Compose(t, filepath.Join("testdata", "tools"), requestflows.Options{}, compose)
	for _, id := range []string{
		"route:GET /health",
		// The tools, and what they may do by the predicate that lists them, though no call says so.
		"tool:search", "tool:publish", "tool:status", "tool:archive",
		"reads:tool:search->service:agent-store",
		"writes:tool:publish->service:agent-store",
		// The dispatcher's case is followed through the built-in's own reach and capabilities.
		`calls:tool:publish->func:(*example.com/tools/server.Server).publish`,
		`writes:func:(*example.com/tools/server.Server).publish->sink:database:sql-database`,
		`reads:func:(*example.com/tools/server.Server).search->sink:database:sql-database`,
		// A branch the Writes predicate guards runs for each tool it lists.
		`calls:tool:publish->func:(*example.com/tools/server.Server).audit`,
		`calls:tool:archive->func:(*example.com/tools/server.Server).audit`,
		// A loop started in the background is an entry point too.
		`calls:background:go server.(*Server).sweep->func:(*example.com/tools/server.Server).sweep`,
		`writes:func:(*example.com/tools/server.Server).sweep->sink:database:sql-database`,
	} {
		if !c.Has(id) {
			t.Errorf("missing %s in %v", id, c.Added())
		}
	}
	// The case testing the call's other field isn't a tool's.
	for _, id := range c.Added() {
		if strings.Contains(id, "validate") {
			t.Errorf("a tool runs validate: %s", id)
		}
	}
	data, _ := c.Entity("tool:publish")
	if data.Data["tool"] != "publish" {
		t.Errorf("tool:publish has data %v", data.Data)
	}
	reaches := c.Metadata["reaches"].(map[string]any)
	if got := reaches["tool:publish"]; !slices.Equal(got.([]string), []string{"SQL database"}) {
		t.Errorf("tool:publish reaches %v", got)
	}
}

func TestPipelinesComposeByName(t *testing.T) {
	names := func(stages requestflows.Pipeline) []string {
		var out []string
		for _, stage := range stages {
			out = append(out, stage.Name)
		}
		return out
	}
	extra := requestflows.Stage{Name: "extra"}
	defaults := requestflows.Default(requestflows.Options{})
	want := []string{"go-request-flows/flag-checks", "go-request-flows/flags", "go-request-flows/routes", "extra", "go-request-flows/reach", "go-request-flows/capabilities", "go-request-flows/route-groups", "go-request-flows/detail"}
	if got := names(defaults.Before(requestflows.StageReach, extra)); !slices.Equal(got, want) {
		t.Errorf("Before: %v", got)
	}
	want = []string{"go-request-flows/flag-checks", "go-request-flows/flags", "go-request-flows/routes", "go-request-flows/reach", "go-request-flows/capabilities", "go-request-flows/route-groups", "go-request-flows/detail", "extra"}
	if got := names(defaults.After(requestflows.StageDetail, extra)); !slices.Equal(got, want) {
		t.Errorf("After: %v", got)
	}
	if got := names(defaults.Replace(requestflows.StageRouteGroups, extra)); got[5] != "extra" || len(got) != len(defaults) {
		t.Errorf("Replace: %v", got)
	}
	if got := names(defaults.Without(requestflows.StageRouteGroups)); slices.Contains(got, requestflows.StageRouteGroups) {
		t.Errorf("Without: %v", got)
	}
	// Composing never changes the default it starts from.
	if got := names(defaults); !slices.Equal(got, []string{"go-request-flows/flag-checks", "go-request-flows/flags", "go-request-flows/routes", "go-request-flows/reach", "go-request-flows/capabilities", "go-request-flows/route-groups", "go-request-flows/detail"}) {
		t.Errorf("Default changed: %v", got)
	}
}

func TestBoundaryReachIsOptInAndDeclaredByTheConvention(t *testing.T) {
	// A convention's own system: anything in the tools package is the tool registry, which a call only reads.
	classify := func(caller, callee *types.Func) (requestflows.Verdict, requestflows.Boundary) {
		if callee.Pkg().Path() == "example.com/tools/tools" {
			return requestflows.Cross, requestflows.Boundary{System: "Tool registry"}
		}
		return requestflows.Follow, requestflows.Boundary{}
	}
	withReach := func(options requestflows.Options) requestflows.Pipeline {
		return compose(options).After(requestflows.StageReach, requestflows.BoundaryReach(classify))
	}
	c := flowstest.Compose(t, filepath.Join("testdata", "tools"), requestflows.Options{}, withReach)
	var reaches []string
	for _, id := range c.Added() {
		if strings.HasPrefix(id, "reaches:") {
			reaches = append(reaches, id)
		}
	}
	want := []string{
		"reaches:background:go server.(*Server).sweep->boundary:sql-database:write",
		// Through the branch Writes guards.
		"reaches:tool:archive->boundary:sql-database:write",
		"reaches:tool:publish->boundary:sql-database:write",
		"reaches:tool:search->boundary:sql-database:call",
	}
	if !slices.Equal(reaches, want) {
		t.Fatalf("reaches %v", reaches)
	}
	publish, _ := c.Relationship("reaches:tool:publish->boundary:sql-database:write")
	// The first path breadth first, through the steps in the order the stages added them: the guarded audit first.
	if publish.Data["via"] != "Server.audit" || !slices.Equal(publish.Data["path"].([]any), []any{"Server.audit"}) {
		t.Errorf("publish reaches through %v", publish.Data)
	}
	if len(c.Volatile) != 2 {
		t.Errorf("the explanation isn't volatile: %v", c.Volatile)
	}
	// The built-in alone draws no boundary reach.
	for _, relationship := range c.BuiltIn.Relationships {
		if relationship.Kind == "reaches" {
			t.Errorf("the built-in drew %s", relationship.ID)
		}
	}
}
