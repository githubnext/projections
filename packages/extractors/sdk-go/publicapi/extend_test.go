package publicapi_test

// The extension conformance test (docs/design/decomposable-built-ins.md): a team's convention composed on top of the
// built-in's default composition, through the public API alone, without changing the built-in. Its passes are the
// example README.md's "Extending" section shows.

import (
	"errors"
	"go/types"
	"path/filepath"
	"reflect"
	"slices"
	"strings"
	"testing"

	"github.com/githubnext/projections/packages/extractors/sdk-go/extractor"
	"github.com/githubnext/projections/packages/extractors/sdk-go/publicapi"
)

// experimental reports whether a package's API may still change: by the team's convention, one with an `exp` element
// in its import path.
func experimental(pkg *types.Package) bool {
	return slices.Contains(strings.Split(pkg.Path(), "/"), "exp")
}

// stability is the team's pass: each declaration of an experimental package says so in its data.
func stability() publicapi.Pass {
	return publicapi.Pass{Name: "stability", Run: func(api *publicapi.API) error {
		for _, d := range api.Declarations() {
			if experimental(d.Package) {
				if d.Data == nil {
					d.Data = map[string]any{}
				}
				d.Data["stability"] = "experimental"
			}
		}
		return nil
	}}
}

// published is the team's choice of the packages its API covers: the importable ones but its test helpers, packages
// whose name ends in test.
func published(pkg *types.Package) bool {
	return publicapi.Importable(pkg) && !strings.HasSuffix(pkg.Name(), "test")
}

// compose is the convention on top of the built-in.
func compose(options publicapi.Options) publicapi.Passes {
	return publicapi.Default(options).
		Replace(publicapi.PassPackages, publicapi.Packages(published)).
		After(publicapi.PassFields, stability())
}

// extract runs a composition over the testdata module.
func extract(t *testing.T, passes func(publicapi.Options) publicapi.Passes) extractor.Extraction {
	t.Helper()
	dir := filepath.Join("testdata", "ledger")
	analysis, err := publicapi.Analyze(dir, []string{"./..."})
	if err != nil {
		t.Fatal(err)
	}
	options := publicapi.Options{Patterns: []string{"./..."}}
	extraction, err := publicapi.Run(analysis, dir, options, passes(options))
	if err != nil {
		t.Fatal(err)
	}
	return extraction
}

func entities(extraction extractor.Extraction) map[string]extractor.Entity {
	out := map[string]extractor.Entity{}
	for _, entity := range extraction.Entities {
		out[entity.ID] = entity
	}
	return out
}

func TestATeamsConventionComposesOnTheDefault(t *testing.T) {
	builtIn := entities(extract(t, publicapi.Default))
	extended := entities(extract(t, compose))

	for _, id := range []string{"go:example.com/ledger/exp/rebalance", "go:example.com/ledger/exp/rebalance.Rebalance"} {
		if got := extended[id].Data["stability"]; got != "experimental" {
			t.Errorf("%s has stability %v", id, got)
		}
	}
	// The test helpers' package is no API of the extension's, though the built-in's.
	if _, ok := builtIn["go:example.com/ledger/ledgertest.New"]; !ok {
		t.Error("the built-in lacks ledgertest.New")
	}
	for id := range extended {
		if strings.Contains(id, "ledgertest") {
			t.Errorf("the extension keeps %s", id)
		}
	}
	// Everything else the built-in draws is there, as the built-in draws it, under the same ID.
	for id, entity := range builtIn {
		if strings.Contains(id, "ledgertest") {
			continue
		}
		got, ok := extended[id]
		if !ok {
			t.Errorf("the extension lacks %s", id)
			continue
		}
		delete(got.Data, "stability")
		if !reflect.DeepEqual(got, entity) {
			t.Errorf("%s differs:\n%#v\n%#v", id, got, entity)
		}
	}
	if _, ok := extended["go:example.com/ledger.Ledger.Add"].Data["stability"]; ok {
		t.Error("a method of a stable package is experimental")
	}
}

func TestACompositionNamingAPassItLacksFails(t *testing.T) {
	analysis, err := publicapi.Analyze(filepath.Join("testdata", "ledger"), []string{"./..."})
	if err != nil {
		t.Fatal(err)
	}
	passes := publicapi.Default(publicapi.Options{}).Before("routes", publicapi.Pass{Name: "mine", Run: func(*publicapi.API) error { return nil }})
	_, err = publicapi.Run(analysis, filepath.Join("testdata", "ledger"), publicapi.Options{}, passes)
	if err == nil || !strings.Contains(err.Error(), "a pass before `routes`") || !strings.Contains(err.Error(), "packages, declarations, methods, fields") {
		t.Errorf("got %v", err)
	}
}

func TestAMissingPassFailsBeforeAnEarlierPassThatFails(t *testing.T) {
	analysis, err := publicapi.Analyze(filepath.Join("testdata", "ledger"), []string{"./..."})
	if err != nil {
		t.Fatal(err)
	}
	fails := publicapi.Pass{Name: "fails", Run: func(*publicapi.API) error { return errors.New("an earlier pass failed") }}
	passes := publicapi.Default(publicapi.Options{}).Before(publicapi.PassPackages, fails).After("nope")
	_, err = publicapi.Run(analysis, filepath.Join("testdata", "ledger"), publicapi.Options{}, passes)
	if err == nil || !strings.Contains(err.Error(), "a pass after `nope`, which it doesn't have") {
		t.Errorf("got %v", err)
	}
}

func TestTheFirstMissingPassIsReportedAndCannotBeLeftOut(t *testing.T) {
	analysis, err := publicapi.Analyze(filepath.Join("testdata", "ledger"), []string{"./..."})
	if err != nil {
		t.Fatal(err)
	}
	mine := publicapi.Pass{Name: "mine", Run: func(*publicapi.API) error { return nil }}
	passes := publicapi.Default(publicapi.Options{}).Replace("nope", mine).Without("missing nope").Before("also-nope")
	says := "was to run a pass in place of `nope`, which it doesn't have; its passes are packages, declarations, methods, fields"
	if err := passes.Check(); err == nil || !strings.Contains(err.Error(), says) {
		t.Errorf("Check: got %v, want it to say %q", err, says)
	}
	_, err = publicapi.Run(analysis, filepath.Join("testdata", "ledger"), publicapi.Options{}, passes)
	if err == nil || !strings.Contains(err.Error(), says) || strings.Contains(err.Error(), "missing nope") {
		t.Errorf("Run: got %v, want it to say %q", err, says)
	}
}

func TestRemovingADeclarationRemovesWhatItContains(t *testing.T) {
	withoutSnapshot := func(options publicapi.Options) publicapi.Passes {
		return publicapi.Default(options).After(publicapi.PassFields, publicapi.Pass{Name: "hide", Run: func(api *publicapi.API) error {
			api.Remove("go:example.com/ledger.Snapshot")
			return nil
		}})
	}
	extraction := extract(t, withoutSnapshot)
	for _, entity := range extraction.Entities {
		if strings.Contains(entity.ID, "Snapshot") {
			t.Errorf("kept %s", entity.ID)
		}
	}
	for _, relationship := range extraction.Relationships {
		if strings.Contains(relationship.ID, "Snapshot") {
			t.Errorf("kept %s", relationship.ID)
		}
	}
	if _, ok := entities(extraction)["go:example.com/ledger.Ledger.Entries"]; !ok {
		t.Error("removed Ledger's field too")
	}
	// An ID no declaration has removes nothing.
	keepAll := func(options publicapi.Options) publicapi.Passes {
		return publicapi.Default(options).After(publicapi.PassFields, publicapi.Pass{Name: "hide", Run: func(api *publicapi.API) error {
			api.Remove("")
			api.Remove("go:example.com/ledger.Missing")
			return nil
		}})
	}
	if got, want := len(extract(t, keepAll).Entities), len(extract(t, publicapi.Default).Entities); got != want {
		t.Errorf("kept %d of %d declarations", got, want)
	}
}
