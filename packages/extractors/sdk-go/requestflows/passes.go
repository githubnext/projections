package requestflows

// Passes: the steps that turn an Analysis into an extraction. Default is the go-request-flows built-in; an extension
// is Default with passes of its own put before or after a named one, or one replaced.

import (
	"fmt"
	"slices"
	"strings"
)

// The default passes' names, in the order Default runs them.
const (
	// PassFlagChecks marks the functions Options.FlagChecks names as flag checks: sugar over Analysis.MarkFlagCheck.
	PassFlagChecks = "flag-checks"
	// PassFlags follows flag keys through the module's own wrappers, so each function checks the flags its calls name.
	PassFlags = "flags"
	// PassRoutes adds each route as an entry point.
	PassRoutes = "routes"
	// PassReach draws each entry point, the functions it reaches (those with one caller in their package folded into
	// it) and the calls between them.
	PassReach = "reach"
	// PassCapabilities draws what each drawn function and literal reads, writes and calls (sinks) and the flags it
	// checks.
	PassCapabilities = "capabilities"
	// PassRouteGroups draws each route in a boundary with the routes that share its leading path segments, even alone.
	PassRouteGroups = "route-groups"
	// PassDetail draws each package as one component when Options.Detail is DetailPackages.
	PassDetail = "detail"
)

// Pass is one named step of a composition.
type Pass struct {
	Name string
	Run  func(*Flow) error
}

// Passes is an ordered composition.
type Passes []Pass

// index is the position of the pass named name, or -1.
func (p Passes) index(name string) int {
	for i, pass := range p {
		if pass.Name == name {
			return i
		}
	}
	return -1
}

// Before is p with add inserted before the pass named name. Without one, the composition fails when it runs, naming the
// passes it has.
func (p Passes) Before(name string, add ...Pass) Passes {
	at := p.index(name)
	if at < 0 {
		return slices.Concat(Passes{p.missing("before", name)}, p)
	}
	return slices.Concat(p[:at], add, p[at:])
}

// After is p with add inserted after the pass named name. Without one, the composition fails when it runs.
func (p Passes) After(name string, add ...Pass) Passes {
	at := p.index(name)
	if at < 0 {
		return slices.Concat(Passes{p.missing("after", name)}, p)
	}
	return slices.Concat(p[:at+1], add, p[at+1:])
}

// Replace is p with the pass named name replaced by with. Without one, the composition fails when it runs.
func (p Passes) Replace(name string, with Pass) Passes {
	at := p.index(name)
	if at < 0 {
		return slices.Concat(Passes{p.missing("in place of", name)}, p)
	}
	out := slices.Clone(p)
	out[at] = with
	return out
}

// Without is p without the pass named name. Without one, the composition fails when it runs.
func (p Passes) Without(name string) Passes {
	at := p.index(name)
	if at < 0 {
		return slices.Concat(Passes{p.missing("without", name)}, p)
	}
	return slices.Concat(p[:at], p[at+1:])
}

// missing is a pass that fails the composition before any other runs: it was to put a pass where (before, after, …)
// one named name it doesn't have, so no other pass's failure comes first.
func (p Passes) missing(where, name string) Pass {
	var names []string
	for _, pass := range p {
		names = append(names, pass.Name)
	}
	return Pass{Name: "missing " + name, Run: func(*Flow) error {
		return fmt.Errorf("the composition was to run a pass %s %q, which it doesn't have; its passes are %s", where, name,
			strings.Join(names, ", "))
	}}
}

// Default is the go-request-flows built-in: the passes its inputs (options) describe.
func Default(options Options) Passes {
	return Passes{
		FlagChecks(options.FlagChecks...),
		Flags(),
		Routes(),
		Reach(),
		Capabilities(),
		RouteGroups(),
		Detail(options.Detail),
	}
}
