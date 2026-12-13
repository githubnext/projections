package requestflows_test

import (
	"go/types"
	"path/filepath"
	"slices"
	"testing"

	"github.com/githubnext/projections/packages/extractors/sdk-go/requestflows"
)

// A function injected into a field and handed to another component is reached through whoever hands it on, even when
// the component is a boundary reach doesn't follow: the route reaches the audit log the configuration injects.
func TestAFunctionHandedOnIsReached(t *testing.T) {
	dir := filepath.Join("testdata", "injected")
	analysis, err := requestflows.Analyze(dir, []string{"./..."})
	if err != nil {
		t.Fatal(err)
	}
	queue := func(_, callee *types.Func) (requestflows.Verdict, requestflows.Boundary) {
		if callee.Pkg().Path() == "example.com/injected/jobs" {
			return requestflows.Cross, requestflows.Boundary{System: "Job queue", Write: true}
		}
		return requestflows.Follow, requestflows.Boundary{}
	}
	options := requestflows.Options{}
	passes := requestflows.Default(options).After(requestflows.PassReach, requestflows.BoundaryReach(queue))
	extraction, err := requestflows.Run(analysis, dir, options, passes)
	if err != nil {
		t.Fatal(err)
	}
	var reaches []string
	for _, relationship := range extraction.Relationships {
		if relationship.Kind == "reaches" {
			reaches = append(reaches, relationship.To)
		}
	}
	slices.Sort(reaches)
	if want := []string{"boundary:job-queue:write", "boundary:sql-database:write"}; !slices.Equal(reaches, want) {
		t.Errorf("reaches %v, want %v", reaches, want)
	}
}
