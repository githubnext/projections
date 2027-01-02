// Package pipeline provides named stages that share a context and the operations an extension composes them with
// (docs/design/extractor-stages.md). A library names its context,
//
//	type Stage = pipeline.Stage[Context]
//	type Pipeline = pipeline.Pipeline[Context]
//
// and its Default; an extension is the default with stages of its own put before or after a named one, one replaced
// or one removed. A composition that names a stage it doesn't have, or has two stages with one name, fails when it is
// checked or run, before any stage runs, with the first such failure, so an earlier stage's error can't hide it.
//
// Preserve is the extension conformance harness: it holds an extension to building on the built-in rather than
// changing what it finds.
package pipeline

import (
	"errors"
	"slices"
	"strings"
)

// Stage is one named step of a pipeline.
type Stage[State any] struct {
	Name string
	Run  func(*State) error
	// Facts are the facts it writes (docs/contracts/fluency.md), each its path under data, such as
	// []string{"contract", "sealed"}: once it runs, the extraction knows them, and a state that embeds [Facts] records
	// them. A fact no stage that ran records is stated unrecorded.
	Facts [][]string
	// failure is what's wrong with the composition, for the stage that reports it, which no name finds.
	failure error
}

// Pipeline is an ordered list of stages that share a context.
type Pipeline[State any] []Stage[State]

// Facts records the facts of the stages that ran (Stage.Facts): a library's context embeds it, and Run records each
// stage's facts on it once the stage runs without failing.
type Facts struct {
	recorded [][]string
}

// Recorded are the facts the stages that ran record, in the order they ran, a fact as often as a stage records it: what
// extractor.Fluency takes to state the extraction's Fluency and Unrecorded.
func (f *Facts) Recorded() [][]string {
	out := make([][]string, 0, len(f.recorded))
	for _, path := range f.recorded {
		out = append(out, slices.Clone(path))
	}
	return out
}

func (f *Facts) record(facts [][]string) {
	for _, path := range facts {
		f.recorded = append(f.recorded, slices.Clone(path))
	}
}

// recorder is a state that embeds Facts.
type recorder interface {
	record(facts [][]string)
}

// say is a shared message (contract.go's) with each {placeholder} filled: pairs holds each placeholder's name and then
// its value.
func say(template string, pairs ...string) string {
	replacements := make([]string, 0, len(pairs))
	for i := 0; i+1 < len(pairs); i += 2 {
		replacements = append(replacements, "{"+pairs[i]+"}", pairs[i+1])
	}
	return strings.NewReplacer(replacements...).Replace(template)
}

// Names are the stages' names, in the order they run.
func (p Pipeline[State]) Names() []string {
	names := []string{}
	for _, stage := range p {
		if stage.failure == nil {
			names = append(names, stage.Name)
		}
	}
	return names
}

// index is the position of the stage named name, or -1.
func (p Pipeline[State]) index(name string) int {
	for i, stage := range p {
		if stage.failure == nil && stage.Name == name {
			return i
		}
	}
	return -1
}

// failing is p with a stage first that fails the composition, saying failure, before any other runs. The first such
// failure stands: a later one doesn't replace it.
func (p Pipeline[State]) failing(failure error) Pipeline[State] {
	for _, stage := range p {
		if stage.failure != nil {
			return slices.Clone(p)
		}
	}
	fails := Stage[State]{Name: "the composition's failure", Run: func(*State) error { return failure }, failure: failure}
	return slices.Concat(Pipeline[State]{fails}, p)
}

// missing is p, failing: it was to put a stage where (before, after, …) one named name it doesn't have.
func (p Pipeline[State]) missing(where, name string) Pipeline[State] {
	return p.failing(errors.New(say(messageStageMissing, "place", where, "name", name, "stages", strings.Join(p.Names(), ", "))))
}

// duplicate is what's wrong when two of the stages have one name: the first name a later stage repeats.
func (p Pipeline[State]) duplicate() error {
	names := p.Names()
	for at, name := range names {
		if slices.Contains(names[:at], name) {
			return errors.New(say(messageStageDuplicate, "name", name, "stages", strings.Join(names, ", ")))
		}
	}
	return nil
}

// unique is p, failing if it has two stages with one name.
func (p Pipeline[State]) unique() Pipeline[State] {
	if err := p.duplicate(); err != nil {
		return p.failing(err)
	}
	return p
}

// Check fails, saying what's wrong, when the composition names a stage it doesn't have or has two stages with one name:
// an extraction checks it before it reads anything, so no other failure comes first.
func (p Pipeline[State]) Check() error {
	for _, stage := range p {
		if stage.failure != nil {
			return stage.failure
		}
	}
	return p.duplicate()
}

// Run checks the composition (Check), then runs each stage over state, in order, recording each stage's facts on a state
// that embeds [Facts] once it runs.
func (p Pipeline[State]) Run(state *State) error {
	if err := p.Check(); err != nil {
		return err
	}
	recording, records := any(state).(recorder)
	for _, stage := range p {
		if err := stage.Run(state); err != nil {
			return err
		}
		if records {
			recording.record(stage.Facts)
		}
	}
	return nil
}

// Before is p with add inserted before the stage named name. Without one, the composition fails when it runs, naming the
// stages it has.
func (p Pipeline[State]) Before(name string, add ...Stage[State]) Pipeline[State] {
	p = p.unique()
	at := p.index(name)
	if at < 0 {
		return p.missing("before", name)
	}
	return slices.Concat(p[:at], add, p[at:]).unique()
}

// After is p with add inserted after the stage named name. Without one, the composition fails when it runs.
func (p Pipeline[State]) After(name string, add ...Stage[State]) Pipeline[State] {
	p = p.unique()
	at := p.index(name)
	if at < 0 {
		return p.missing("after", name)
	}
	return slices.Concat(p[:at+1], add, p[at+1:]).unique()
}

// Replace is p with the stage named name replaced by with. Without one, the composition fails when it runs.
func (p Pipeline[State]) Replace(name string, with Stage[State]) Pipeline[State] {
	p = p.unique()
	at := p.index(name)
	if at < 0 {
		return p.missing("in place of", name)
	}
	out := slices.Clone(p)
	out[at] = with
	return out.unique()
}

// Without is p without the stage named name. Without one, the composition fails when it runs. Two stages with one name
// already fail it, whichever this removes.
func (p Pipeline[State]) Without(name string) Pipeline[State] {
	p = p.unique()
	at := p.index(name)
	if at < 0 {
		return p.missing("without", name)
	}
	return slices.Concat(p[:at], p[at+1:])
}
