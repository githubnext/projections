// Package passes is the composition a composable built-in's library runs: named steps over its state, and the
// operations an extension composes them with (docs/design/extractor-passes.md). A library names its state,
//
//	type Pass = passes.Pass[Flow]
//	type Passes = passes.Passes[Flow]
//
// and its Default; an extension is the default with passes of its own put before or after a named one, one replaced
// or one removed. A composition that names a pass it doesn't have, or has two passes with one name, fails when it is
// checked or run, before any pass runs, with the first such failure, so an earlier pass's error can't hide it.
//
// Preserve is the extension conformance harness: it holds an extension to building on the built-in rather than
// changing what it finds.
package passes

import (
	"errors"
	"slices"
	"strings"
)

// Pass is one named step of a composition.
type Pass[State any] struct {
	Name string
	Run  func(*State) error
	// failure is what's wrong with the composition, for the pass that reports it, which no name finds.
	failure error
}

// Passes is an ordered composition.
type Passes[State any] []Pass[State]

// say is a shared message (contract.go's) with each {placeholder} filled: pairs holds each placeholder's name and then
// its value.
func say(template string, pairs ...string) string {
	replacements := make([]string, 0, len(pairs))
	for i := 0; i+1 < len(pairs); i += 2 {
		replacements = append(replacements, "{"+pairs[i]+"}", pairs[i+1])
	}
	return strings.NewReplacer(replacements...).Replace(template)
}

// Names are the passes' names, in the order they run.
func (p Passes[State]) Names() []string {
	names := []string{}
	for _, pass := range p {
		if pass.failure == nil {
			names = append(names, pass.Name)
		}
	}
	return names
}

// index is the position of the pass named name, or -1.
func (p Passes[State]) index(name string) int {
	for i, pass := range p {
		if pass.failure == nil && pass.Name == name {
			return i
		}
	}
	return -1
}

// failing is p with a pass first that fails the composition, saying failure, before any other runs. The first such
// failure stands: a later one doesn't replace it.
func (p Passes[State]) failing(failure error) Passes[State] {
	for _, pass := range p {
		if pass.failure != nil {
			return slices.Clone(p)
		}
	}
	fails := Pass[State]{Name: "the composition's failure", Run: func(*State) error { return failure }, failure: failure}
	return slices.Concat(Passes[State]{fails}, p)
}

// missing is p, failing: it was to put a pass where (before, after, …) one named name it doesn't have.
func (p Passes[State]) missing(where, name string) Passes[State] {
	return p.failing(errors.New(say(messagePassMissing, "place", where, "name", name, "passes", strings.Join(p.Names(), ", "))))
}

// duplicate is what's wrong when two of the passes have one name: the first name a later pass repeats.
func (p Passes[State]) duplicate() error {
	names := p.Names()
	for at, name := range names {
		if slices.Contains(names[:at], name) {
			return errors.New(say(messagePassDuplicate, "name", name, "passes", strings.Join(names, ", ")))
		}
	}
	return nil
}

// unique is p, failing if it has two passes with one name.
func (p Passes[State]) unique() Passes[State] {
	if err := p.duplicate(); err != nil {
		return p.failing(err)
	}
	return p
}

// Check fails, saying what's wrong, when the composition names a pass it doesn't have or has two passes with one name:
// an extraction checks it before it reads anything, so no other failure comes first.
func (p Passes[State]) Check() error {
	for _, pass := range p {
		if pass.failure != nil {
			return pass.failure
		}
	}
	return p.duplicate()
}

// Run checks the composition (Check), then runs each pass over state, in order.
func (p Passes[State]) Run(state *State) error {
	if err := p.Check(); err != nil {
		return err
	}
	for _, pass := range p {
		if err := pass.Run(state); err != nil {
			return err
		}
	}
	return nil
}

// Before is p with add inserted before the pass named name. Without one, the composition fails when it runs, naming the
// passes it has.
func (p Passes[State]) Before(name string, add ...Pass[State]) Passes[State] {
	p = p.unique()
	at := p.index(name)
	if at < 0 {
		return p.missing("before", name)
	}
	return slices.Concat(p[:at], add, p[at:]).unique()
}

// After is p with add inserted after the pass named name. Without one, the composition fails when it runs.
func (p Passes[State]) After(name string, add ...Pass[State]) Passes[State] {
	p = p.unique()
	at := p.index(name)
	if at < 0 {
		return p.missing("after", name)
	}
	return slices.Concat(p[:at+1], add, p[at+1:]).unique()
}

// Replace is p with the pass named name replaced by with. Without one, the composition fails when it runs.
func (p Passes[State]) Replace(name string, with Pass[State]) Passes[State] {
	p = p.unique()
	at := p.index(name)
	if at < 0 {
		return p.missing("in place of", name)
	}
	out := slices.Clone(p)
	out[at] = with
	return out.unique()
}

// Without is p without the pass named name. Without one, the composition fails when it runs. Two passes with one name
// already fail it, whichever this removes.
func (p Passes[State]) Without(name string) Passes[State] {
	p = p.unique()
	at := p.index(name)
	if at < 0 {
		return p.missing("without", name)
	}
	return slices.Concat(p[:at], p[at+1:])
}
