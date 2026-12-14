package requestflows

// The path dispatch walk: each segments variable's branches, the segments handed on, and the routes.

import (
	"go/token"
	"go/types"
	"slices"
	"sort"
	"strings"
)

// pathWalk is the dispatch walk over the segments variables learned so far, each with its bases (one for each prefix
// and segments its callers hand it, in key order) and the function whose branches test it.
type pathWalk struct {
	facts    *Facts
	position func(*types.Func) token.Position
	bases    map[*types.Var][]pathBase
	owners   map[*types.Var]*types.Func
}

// handoff is a call inside a branch that hands a segments variable, or a slice of it, to a module function.
type handoff struct {
	callee *types.Func
	Argument
}

// visit calls each branch of each segments variable's function that matches segments, for each of the variable's
// bases, with its match, whether a branch it is inside is a route already, and the calls in it that hand the segments
// on.
func (w pathWalk) visit(each func(variable *types.Var, at int, m pathMatch, inRoute bool, handed []handoff)) {
	for _, variable := range w.variables() {
		for _, base := range w.bases[variable] {
			w.visitBase(variable, base, each)
		}
	}
}

func (w pathWalk) visitBase(variable *types.Var, base pathBase, each func(*types.Var, int, pathMatch, bool, []handoff)) {
	fn, routes := w.owners[variable], map[int]bool{}
	for _, at := range w.facts.BranchesIn(fn) {
		m, own, inRoute := pathMatch{pathBase: base}, false, false
		for _, outer := range w.facts.chainIndexes(at) {
			next, found := readPath(w.facts.Branches[outer], variable, m)
			if found {
				m = next
			}
			own = found && outer == at
			inRoute = inRoute || outer != at && routes[outer]
		}
		if !own {
			continue
		}
		handed := w.handed(fn, at, variable)
		routes[at] = len(handed) == 0
		each(variable, at, m, inRoute, handed)
	}
}

// variables are the segments variables, in source order.
func (w pathWalk) variables() []*types.Var {
	out := make([]*types.Var, 0, len(w.bases))
	for variable := range w.bases {
		out = append(out, variable)
	}
	sort.Slice(out, func(i, j int) bool { return out[i].Pos() < out[j].Pos() })
	return out
}

func (w pathWalk) handed(fn *types.Func, at int, variable *types.Var) []handoff {
	var out []handoff
	for _, call := range w.facts.CallsIn(fn) {
		for _, argument := range call.Arguments {
			if argument.Value.Root == variable && len(argument.Value.Path) == 0 && w.facts.within(call.Branch, at) {
				out = append(out, handoff{call.Callee, argument})
			}
		}
	}
	return out
}

// learn teaches each dispatcher handed segments the bases its callers matched, until no dispatcher learns more.
func (w *pathWalk) learn() {
	for range maxPathHandoffs {
		// What each variable was taught so far stays: bases only grow, so the walk settles.
		learned := make(map[*types.Var][]pathBase, len(w.bases))
		for variable, bases := range w.bases {
			learned[variable] = bases
		}
		w.visit(func(_ *types.Var, _ int, m pathMatch, _ bool, handed []handoff) {
			for _, h := range handed {
				for _, base := range m.shifted(h.Low) {
					learned[h.Param] = withBase(learned[h.Param], base)
				}
				w.owners[h.Param] = h.callee
			}
		})
		if sameBases(learned, w.bases) {
			return
		}
		w.bases = learned
	}
}

// withBase adds base to bases once, keeping them in key order and at most maxPathBases.
func withBase(bases []pathBase, base pathBase) []pathBase {
	key := base.key()
	at, found := slices.BinarySearchFunc(bases, key, func(b pathBase, key string) int { return strings.Compare(b.key(), key) })
	if found || at >= maxPathBases {
		return bases
	}
	return slices.Insert(slices.Clone(bases), at, base)[:min(len(bases)+1, maxPathBases)]
}

func sameBases(a, b map[*types.Var][]pathBase) bool {
	if len(a) != len(b) {
		return false
	}
	for variable, bases := range a {
		if !slices.EqualFunc(bases, b[variable], func(x, y pathBase) bool { return x.key() == y.key() }) {
			return false
		}
	}
	return true
}

// routes are the branches that serve routes, and each dispatcher's fallback: one handed segments after a longer
// prefix than the root's, with no segments matched below it, that serves routes of its own.
func (w pathWalk) routes(rootPrefix string) []PathRoute {
	var out []PathRoute
	serving := map[*types.Func]bool{}
	w.visit(func(variable *types.Var, at int, m pathMatch, inRoute bool, handed []handoff) {
		if len(handed) > 0 || inRoute {
			return
		}
		fn := w.owners[variable]
		serving[fn] = true
		for _, pattern := range m.patterns() {
			out = append(out, PathRoute{Pattern: pattern, Func: fn, Branch: at, Position: w.facts.Branches[at].Position, facts: w.facts})
		}
	})
	for _, variable := range w.variables() {
		fn := w.owners[variable]
		for _, base := range w.bases[variable] {
			if serving[fn] && len(base.segments) == 0 && base.prefix != rootPrefix {
				out = append(out, PathRoute{Pattern: strings.TrimSuffix(base.prefix, "/"), Func: fn, Branch: -1, Position: w.position(fn), facts: w.facts})
			}
		}
	}
	sort.SliceStable(out, func(i, j int) bool {
		return out[i].Pattern < out[j].Pattern || out[i].Pattern == out[j].Pattern && out[i].Branch < out[j].Branch
	})
	return slices.CompactFunc(out, func(a, b PathRoute) bool {
		return a.Pattern == b.Pattern && a.Branch == b.Branch && a.Func == b.Func
	})
}
