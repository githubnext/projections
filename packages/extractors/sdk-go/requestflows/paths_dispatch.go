package requestflows

// Path dispatch: a handler that splits the request path into segments and serves each route in a branch that tests
// them, handing the rest of the path to another dispatcher where a branch matches only its head.
//
//	segments := strings.Split(strings.TrimPrefix(r.URL.Path, "/shop/"), "/")
//	switch {
//	case len(segments) == 2 && segments[0] == "stores": // /shop/stores/{}
//		h.store(w, r, segments[1])
//	case len(segments) >= 3 && segments[2] == "orders": // handed on: orders refines /shop/{}/{}/orders/…
//		h.orders(w, r, segments[1], segments[2:])
//	}
//
// The routes are read from the Branches and Calls facts: no code runs and nothing is parsed again.

import (
	"fmt"
	"go/token"
	"go/types"
	"slices"
)

const (
	// pathPlaceholder is a segment matched by position only, and pathOpen ends a pattern longer paths match too.
	pathPlaceholder = "{}"
	pathOpen        = "/…"
	// maxPathHandoffs bounds how many dispatchers deep segments are followed, and maxPathBases how many prefixes one
	// dispatcher is followed under.
	maxPathHandoffs = 8
	maxPathBases    = 32
)

// PathDispatch names a path dispatcher: Func as Analysis.Function names it, Variable the local it splits the request
// path into, and Prefix the URL prefix the segments start after (`/shop/`).
type PathDispatch struct {
	Func     string
	Variable string
	Prefix   string
}

// PathRoute is a route a path dispatcher serves. Pattern is its path: the segments matched, `{}` for one matched by
// position only, and a trailing `/…` when longer paths match too. Func is the dispatcher that serves it, in the branch
// at index Branch in Facts.Branches, or in none (-1) for a dispatcher's fallback: the route it was handed, served by
// whatever its branches don't match.
type PathRoute struct {
	Pattern  string
	Func     *types.Func
	Branch   int
	Position token.Position
	facts    *Facts
}

// Runs are the module functions the route runs, in source order: what its branch calls (each call that keep keeps;
// nil keeps all), or the dispatcher itself for a fallback.
func (r PathRoute) Runs(keep func(Call) bool) []*types.Func {
	facts := r.facts
	if r.Branch < 0 {
		return []*types.Func{r.Func}
	}
	if facts == nil || r.Branch >= len(facts.Branches) {
		return nil
	}
	var out []*types.Func
	for _, call := range facts.CallsIn(r.Func) {
		if facts.within(call.Branch, r.Branch) && (keep == nil || keep(call)) && !slices.Contains(out, call.Callee) {
			out = append(out, call.Callee)
		}
	}
	return out
}

// within is whether the branch at index is the one at outer or inside it.
func (f *Facts) within(index, outer int) bool {
	for at := index; at >= 0 && at < len(f.Branches); at = f.Branches[at].Parent {
		if at == outer {
			return true
		}
	}
	return false
}

// PathRoutes are the routes the dispatcher serves, by pattern and position. A branch is a route when it matches
// segments (`segments[0] == "stores"`, or one of several values at one index joined by ||; a length test alone only
// below segments matched already) and hands no segments on; a branch that passes the segments, or a slice of them,
// to a module function teaches that function the segments matched so far, through any number of hand-offs; a function
// handed segments by callers that matched different ones serves its routes under each. A route's patterns are one per
// value of its first alternative segment.
func (a *Analysis) PathRoutes(dispatch PathDispatch) ([]PathRoute, error) {
	root, err := a.Function(dispatch.Func)
	if err != nil {
		return nil, err
	}
	facts := a.Facts()
	walk := pathWalk{facts: facts, position: a.Position, bases: map[*types.Var][]pathBase{}, owners: map[*types.Var]*types.Func{}}
	for _, at := range facts.BranchesIn(root) {
		for _, condition := range facts.Branches[at].Conditions {
			for _, c := range condition.Any {
				if variable := c.Subject.Root; variable != nil && variable.Name() == dispatch.Variable && walk.owners[variable] == nil {
					walk.bases[variable], walk.owners[variable] = []pathBase{{prefix: dispatch.Prefix}}, root
				}
			}
		}
	}
	if len(walk.bases) == 0 {
		return nil, fmt.Errorf("%s tests no segments of a variable %s: name the local it splits the request path into, "+
			"whose elements its branches compare with constants (`%s[0] == \"stores\"`)", dispatch.Func, dispatch.Variable, dispatch.Variable)
	}
	walk.learn()
	return walk.routes(dispatch.Prefix), nil
}

// chainIndexes are the indexes of the branch at index and the branches it is inside, outermost first.
func (f *Facts) chainIndexes(index int) []int {
	var out []int
	for at := index; at >= 0 && at < len(f.Branches); at = f.Branches[at].Parent {
		out = append([]int{at}, out...)
	}
	return out
}
