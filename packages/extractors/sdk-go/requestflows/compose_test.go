package requestflows_test

import (
	"path/filepath"
	"strings"
	"testing"

	"github.com/githubnext/projections/packages/extractors/sdk-go/requestflows"
)

// run runs passes over the tools fixture.
func run(t *testing.T, passes requestflows.Passes) error {
	t.Helper()
	dir := filepath.Join("testdata", "tools")
	analysis, err := requestflows.Analyze(dir, []string{"./..."})
	if err != nil {
		t.Fatal(err)
	}
	_, err = requestflows.Run(analysis, dir, requestflows.Options{}, passes)
	return err
}

func TestACompositionFailsSayingWhatToFix(t *testing.T) {
	defaults := requestflows.Default(requestflows.Options{})
	for _, c := range []struct {
		name   string
		passes requestflows.Passes
		says   string
	}{
		{"a missing pass", defaults.Before("rech", requestflows.Pass{Name: "x", Run: func(*requestflows.Flow) error { return nil }}),
			`was to run a pass before "rech", which it doesn't have; its passes are flag-checks, flags, routes, reach`},
		{"a panic", defaults.After(requestflows.PassRoutes, requestflows.Pass{Name: "broken", Run: func(*requestflows.Flow) error {
			var entries []*requestflows.Entry
			_ = entries[1]
			return nil
		}}), `pass "broken" failed: runtime error: index out of range`},
		{"a reserved namespace", defaults.Before(requestflows.PassReach, requestflows.Dispatch("route", requestflows.ByField("tools.Call", "Name"))),
			`namespace "route" is the built-in's own`},
		{"an unknown field", defaults.Before(requestflows.PassReach, requestflows.Dispatch("tool", requestflows.ByField("tools.Call", "Tool"))),
			`tools.Call has no field Tool`},
		{"an unknown type", defaults.Before(requestflows.PassReach, requestflows.Dispatch("tool", requestflows.ByField("tools.Request", "Name"))),
			`the module declares no type tools.Request: name it relative to the module example.com/tools`},
		{"an unknown function", defaults.Before(requestflows.PassReach, requestflows.Pass{Name: "lookup", Run: func(flow *requestflows.Flow) error {
			_, err := flow.Function("tools.readOnly")
			return err
		}}), `the module declares no function tools.readOnly`},
	} {
		err := run(t, c.passes)
		if err == nil || !strings.Contains(err.Error(), c.says) {
			t.Errorf("%s: got %v, want it to say %q", c.name, err, c.says)
		}
	}
}

func TestAnEntryPointIsAddedOncePerID(t *testing.T) {
	err := run(t, requestflows.Passes{{Name: "entries", Run: func(flow *requestflows.Flow) error {
		first, err := flow.AddEntry("tool", "search", "search", nil)
		if err != nil {
			return err
		}
		again, err := flow.AddEntry("tool", "search", "Search", nil)
		if err != nil {
			return err
		}
		if first != again || len(flow.Entries()) != 1 || first.ID != "tool:search" || first.Kind != "tool" {
			t.Errorf("added %v and %v: %v", first, again, flow.Entries())
		}
		if _, err := flow.AddEntry("Tools", "x", "x", nil); err == nil {
			t.Error("a namespace with capitals was accepted")
		}
		return nil
	}}})
	if err != nil {
		t.Fatal(err)
	}
}
