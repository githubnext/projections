package main

import (
	"encoding/json"
	"errors"

	"github.com/githubnext/projections/packages/extractors/sdk-go/extractor"
	"github.com/githubnext/projections/packages/extractors/sdk-go/extractor/pipeline"
)

// ran is a composition case's state: the names of the stages that ran.
type ran []string

// stage records its name when it runs; one named fails fails.
func stage(name string) pipeline.Stage[ran] {
	return pipeline.Stage[ran]{Name: name, Run: func(state *ran) error {
		if name == "fails" {
			return errors.New("the stage `fails` ran")
		}
		*state = append(*state, name)
		return nil
	}}
}

func named(names []string) []pipeline.Stage[ran] {
	var out []pipeline.Stage[ran]
	for _, name := range names {
		out = append(out, stage(name))
	}
	return out
}

// composition composes the case's stages as it says, then checks them or runs them, answering the names in order.
func composition(text json.RawMessage) (any, error) {
	var c struct {
		Stages     []string            `json:"stages"`
		Operations [][]json.RawMessage `json:"operations"`
		Run        bool                `json:"run"`
	}
	if err := json.Unmarshal(text, &c); err != nil {
		return nil, err
	}
	byName := func(given json.RawMessage) (pipeline.Stage[ran], error) {
		var name string
		err := json.Unmarshal(given, &name)
		return stage(name), err
	}
	composed, err := compose(named(c.Stages), c.Operations, byName)
	if err != nil {
		return nil, err
	}
	if c.Run {
		state := ran{}
		if err := composed.Run(&state); err != nil {
			return nil, err
		}
		return state, nil
	}
	if err := composed.Check(); err != nil {
		return nil, err
	}
	return composed.Names(), nil
}

// compose is stages composed as operations say, as composition and fluency cases write them: ["before" or "after",
// name, [stage…]], ["replace", name, stage] or ["without", name], each stage read by read.
func compose[State any](stages pipeline.Pipeline[State], operations [][]json.RawMessage,
	read func(json.RawMessage) (pipeline.Stage[State], error),
) (pipeline.Pipeline[State], error) {
	for _, operation := range operations {
		var verb, name string
		if err := errors.Join(json.Unmarshal(operation[0], &verb), json.Unmarshal(operation[1], &name)); err != nil {
			return nil, err
		}
		switch verb {
		case "before", "after":
			var given []json.RawMessage
			if err := json.Unmarshal(operation[2], &given); err != nil {
				return nil, err
			}
			var add []pipeline.Stage[State]
			for _, each := range given {
				added, err := read(each)
				if err != nil {
					return nil, err
				}
				add = append(add, added)
			}
			if verb == "before" {
				stages = stages.Before(name, add...)
			} else {
				stages = stages.After(name, add...)
			}
		case "replace":
			with, err := read(operation[2])
			if err != nil {
				return nil, err
			}
			stages = stages.Replace(name, with)
		case "without":
			stages = stages.Without(name)
		default:
			return nil, errors.New("no operation " + verb)
		}
	}
	return stages, nil
}

// fluent is a fluency case's state: the facts of the stages that ran.
type fluent struct {
	pipeline.Facts
}

// fluency composes the case's stages, each recording its facts and doing nothing else, runs them, and answers the
// fluency and unrecorded the extraction states.
func fluency(text json.RawMessage) (any, error) {
	var c struct {
		Schema       string              `json:"schema"`
		Vocabularies []string            `json:"vocabularies"`
		Stages       []json.RawMessage   `json:"stages"`
		Operations   [][]json.RawMessage `json:"operations"`
	}
	if err := json.Unmarshal(text, &c); err != nil {
		return nil, err
	}
	read := func(given json.RawMessage) (pipeline.Stage[fluent], error) {
		var s struct {
			Name  string     `json:"name"`
			Facts [][]string `json:"facts"`
		}
		err := json.Unmarshal(given, &s)
		return pipeline.Stage[fluent]{Name: s.Name, Run: func(*fluent) error { return nil }, Facts: s.Facts}, err
	}
	var stages pipeline.Pipeline[fluent]
	for _, given := range c.Stages {
		each, err := read(given)
		if err != nil {
			return nil, err
		}
		stages = append(stages, each)
	}
	composed, err := compose(stages, c.Operations, read)
	if err != nil {
		return nil, err
	}
	var state fluent
	if err := composed.Run(&state); err != nil {
		return nil, err
	}
	levels, unrecorded, err := extractor.Fluency(c.Schema, c.Vocabularies, state.Recorded())
	if err != nil {
		return nil, err
	}
	stated := map[string]any{}
	if levels != nil {
		stated["fluency"] = levels
	}
	if unrecorded != nil {
		stated["unrecorded"] = unrecorded
	}
	return stated, nil
}

// preservation runs the harness over the built-in's extraction and the extension's (again, the second time).
func preservation(text json.RawMessage) (any, error) {
	var c struct {
		BuiltIn  extractor.Extraction  `json:"builtIn"`
		Extended extractor.Extraction  `json:"extended"`
		Again    *extractor.Extraction `json:"again"`
	}
	if err := json.Unmarshal(text, &c); err != nil {
		return nil, err
	}
	runs := 0
	found, err := pipeline.Preserve(
		func() (extractor.Extraction, error) { return c.BuiltIn, nil },
		func() (extractor.Extraction, error) {
			runs++
			if runs > 1 && c.Again != nil {
				return *c.Again, nil
			}
			return c.Extended, nil
		},
		nil,
	)
	if err != nil {
		return nil, err
	}
	return map[string]any{"added": found.Added}, nil
}

// wellFormed runs the harness over one extraction, as the built-in's and the extension's alike.
func wellFormed(text json.RawMessage) (any, error) {
	var c struct {
		Extraction extractor.Extraction `json:"extraction"`
	}
	if err := json.Unmarshal(text, &c); err != nil {
		return nil, err
	}
	drawn := func() (extractor.Extraction, error) { return c.Extraction, nil }
	if _, err := pipeline.Preserve(drawn, drawn, nil); err != nil {
		return nil, err
	}
	return map[string]any{"wellFormed": true}, nil
}
