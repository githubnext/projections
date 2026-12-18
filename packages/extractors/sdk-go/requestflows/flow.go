package requestflows

// The context stages share: the analysis, the graph, the entry points and what the reach stage decided.

import (
	"go/types"
	"path/filepath"
	"strings"

	"github.com/githubnext/projections/packages/extractors/sdk-go/extractor"
)

// Context is what stages share: the analysis they draw from, the graph they draw, the entry points and the metadata.
type Context struct {
	*Analysis
	Options  Options
	Graph    *Graph
	Metadata map[string]any
	// entries are the entry points, in the order stages added them, and byID each by its ID.
	entries []*Entry
	byID    map[string]*Entry
	// drawn and folds are the Reach stage's decisions, which Capabilities follows.
	drawn map[*types.Func]bool
	folds map[*types.Func][]string
	// frameworks are the router libraries the routes are registered with.
	frameworks map[string]bool
	// root is the module directory evidence is relative to.
	root string
	// volatile are the data paths whose differences are expected variation (see Volatile).
	volatile []extractor.Volatile
}

// Volatile declares a data path of the extraction's items whose differences are expected variation, never a change,
// such as one of several equally good explanations (see extractor.Volatile).
func (cx *Context) Volatile(v extractor.Volatile) { cx.volatile = append(cx.volatile, v) }

// Evidence is the evidence for a position: its file relative to the module directory, or none outside it.
func (cx *Context) Evidence(file string, line int) []extractor.Evidence {
	if file == "" {
		return nil
	}
	if !filepath.IsAbs(file) {
		file = filepath.Join(cx.root, filepath.FromSlash(file))
	}
	relative, err := filepath.Rel(cx.root, file)
	if err != nil || strings.HasPrefix(relative, "..") {
		return nil
	}
	return []extractor.Evidence{{Kind: "source", Source: filepath.ToSlash(relative), Location: &extractor.Location{Line: line}}}
}

// Component draws fn, in a boundary for its package, and returns its ID (`func:` and its full name).
func (cx *Context) Component(fn *types.Func, role string) string {
	core := cx.f
	id := "func:" + fn.FullName()
	pkgID := "package:" + fn.Pkg().Path()
	cx.Graph.Entity(&extractor.Entity{ID: pkgID, Kind: "package", Label: core.packageLabel(fn.Pkg()), Data: map[string]any{"importPath": fn.Pkg().Path()}})
	kind := role
	if kind == "" {
		kind = "function"
	}
	entity := &extractor.Entity{ID: id, Kind: kind, Label: shortName(fn), Data: map[string]any{"function": fn.FullName()}}
	if names := cx.folds[fn]; len(names) > 0 {
		entity.Data["folds"] = names
	}
	if facts := core.funcs[fn]; facts != nil {
		entity.Data["implementationDigest"] = facts.implementationDigest
		entity.Evidence = cx.Evidence(facts.file, facts.line)
	}
	cx.Graph.Entity(entity)
	cx.Graph.Relate("contains", pkgID, id, nil)
	return id
}

// drawEntry draws an entry point's entity.
func (cx *Context) drawEntry(entry *Entry) error {
	return draw(cx.Graph, Node[any]{ID: entry.ID, Kind: entry.Kind, Label: entry.Label, Data: entry.Data, Evidence: cx.Evidence(entry.File, entry.Line)})
}

// roles are the roles entry points give functions: a handler's wins over any other.
func (cx *Context) roles() map[*types.Func]string {
	roles := map[*types.Func]string{}
	for _, entry := range cx.entries {
		for _, step := range entry.Steps {
			if step.Func == nil {
				continue
			}
			// A handler's role wins over any other; between others, the first in byte order.
			current := roles[step.Func]
			if current == "" || step.Role == RoleHandler || current != RoleHandler && step.Role < current {
				roles[step.Func] = step.Role
			}
		}
	}
	return roles
}

// walkFolded visits start and, through calls, every function folded into it (not drawn), once each, depth first.
func (cx *Context) walkFolded(start *fnFacts, visit func(*fnFacts), drawnCallee func(*types.Func)) {
	core := cx.f
	visited := map[*fnFacts]bool{}
	stack := []*fnFacts{start}
	for len(stack) > 0 {
		facts := stack[len(stack)-1]
		stack = stack[:len(stack)-1]
		if visited[facts] {
			continue
		}
		visited[facts] = true
		visit(facts)
		for _, callee := range core.callees(facts) {
			switch {
			case cx.drawn[callee]:
				drawnCallee(callee)
			case core.funcs[callee] != nil:
				stack = append(stack, core.funcs[callee])
			}
		}
	}
}
