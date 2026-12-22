package requestflows

// How much of each package is drawn: its entry functions, or the package alone.

import (
	"reflect"
	"sort"
	"strings"

	"github.com/githubnext/projections/packages/extractors/sdk-go/extractor"
)

// DetailLevel is what each package draws (inputs.detail). It never depends on the module's size: a comparison's
// revisions are extracted one at a time, and a package graph merges every call between two packages into one
// relationship, so the changes a pull request makes (which functions call what) would vanish from a large module's
// comparison. The architecture renderer collapses unchanged boundaries in a large comparison instead.
type DetailLevel string

const (
	// DetailFunctions draws each package's entry functions (the default).
	DetailFunctions DetailLevel = "functions"
	// DetailPackages draws each package as one component.
	DetailPackages DetailLevel = "packages"
)

// ParseDetail reads inputs.detail: functions (also when empty) or packages.
func ParseDetail(text string) (DetailLevel, error) {
	switch DetailLevel(text) {
	case "", DetailFunctions:
		return DetailFunctions, nil
	case DetailPackages:
		return DetailPackages, nil
	}
	return "", detailError()
}

// detailError is the failure of an inputs.detail that isn't a detail level.
func detailError() error {
	return extractor.Fail("inputs.detail isn't a detail level: set it to functions or packages",
		&extractor.Diagnostic{Message: "inputs.detail must be functions or packages"})
}

// Detail draws each package as one component when level is DetailPackages: the functions it contains go, their
// relationships join the package, those within one package are dropped, and a relationship's data stays only where
// every one it joins agrees. It records the level in metadata.detail.
func Detail(level DetailLevel) Stage {
	return Stage{Name: StageDetail, Run: func(cx *Context) error {
		if level == "" {
			level = DetailFunctions
		}
		cx.Metadata["detail"] = string(level)
		if level == DetailPackages {
			cx.Graph.Replace(packages(cx.Graph.Entities(), cx.Graph.Relationships()))
		}
		return nil
	}}
}

// joinedKey is a relationship joined to packages: its kind and ends.
type joinedKey struct{ kind, from, to string }

// joinedData is the data every relationship a joined one stands for agrees on, or none when they disagree.
type joinedData struct {
	data   map[string]any
	agreed bool
}

func packages(entities []*extractor.Entity, relationships []*extractor.Relationship) ([]*extractor.Entity, []*extractor.Relationship) {
	pkg := map[string]string{}
	for _, r := range relationships {
		if r.Kind == "contains" && strings.HasPrefix(r.From, "package:") {
			pkg[r.To] = r.From
		}
	}
	var kept []*extractor.Entity
	for _, e := range entities {
		if _, contained := pkg[e.ID]; !contained {
			kept = append(kept, e)
		}
	}
	joined := map[joinedKey]*joinedData{}
	var order []joinedKey
	var out []*extractor.Relationship
	for _, r := range relationships {
		if _, contained := pkg[r.To]; r.Kind == "contains" && contained {
			continue
		}
		from, fromContained := pkg[r.From]
		to, toContained := pkg[r.To]
		if !fromContained && !toContained {
			out = append(out, r)
			continue
		}
		if !fromContained {
			from = r.From
		}
		if !toContained {
			to = r.To
		}
		if from == to {
			continue
		}
		key := joinedKey{r.Kind, from, to}
		if found, ok := joined[key]; ok {
			if found.agreed && !reflect.DeepEqual(found.data, r.Data) {
				found.data, found.agreed = nil, false
			}
			continue
		}
		joined[key] = &joinedData{data: r.Data, agreed: true}
		order = append(order, key)
	}
	seen := map[string]bool{}
	for _, r := range out {
		seen[r.ID] = true
	}
	for _, key := range order {
		id := RelationshipID(key.kind, key.from, key.to)
		if seen[id] {
			continue
		}
		seen[id] = true
		out = append(out, &extractor.Relationship{ID: id, Kind: key.kind, From: key.from, To: key.to, Data: joined[key].data})
	}
	sort.Slice(out, func(i, j int) bool { return out[i].ID < out[j].ID })
	return kept, out
}
