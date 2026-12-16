package publicapi

// Passes: the steps that turn an Analysis into the API. Default is the go-public-api built-in; an extension is Default
// with passes of its own put before or after a named one, or one replaced.

import (
	"fmt"
	"slices"
	"strings"
)

// The default passes' names, in the order Default runs them.
const (
	// PassPackages adds each package the API covers: by default, each matched package other modules can import.
	PassPackages = "packages"
	// PassDeclarations adds each exported package-level constant, variable, function and type of those packages.
	PassDeclarations = "declarations"
	// PassMethods adds each exported method of those types: an interface's methods, or a type's method set.
	PassMethods = "methods"
	// PassFields adds each exported field a selector reaches on those structs, promoted ones included.
	PassFields = "fields"
)

// The kinds of the declarations the default passes add.
const (
	KindPackage  = "package"
	KindConstant = "constant"
	KindVariable = "variable"
	KindFunction = "function"
	KindType     = "type"
	KindMethod   = "method"
	KindField    = "field"
)

// Pass is one named step of a composition.
type Pass struct {
	Name string
	Run  func(*API) error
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
	return Pass{Name: "missing " + name, Run: func(*API) error {
		return fmt.Errorf("the composition was to run a pass %s %q, which it doesn't have; its passes are %s", where, name,
			strings.Join(names, ", "))
	}}
}

// Default is the go-public-api built-in: the passes its inputs (options) describe. Its inputs choose only what is
// loaded, so every composition has the same passes.
func Default(Options) Passes {
	return Passes{
		Packages(Importable),
		Declarations(),
		Methods(),
		Fields(),
	}
}
