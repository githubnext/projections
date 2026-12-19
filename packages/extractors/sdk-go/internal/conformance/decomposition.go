package main

import (
	"encoding/json"
	"errors"

	"github.com/githubnext/projections/packages/extractors/sdk-go/extractor"
	"github.com/githubnext/projections/packages/extractors/sdk-go/extractor/passes"
)

// ran is a composition case's state: the names of the passes that ran.
type ran []string

// pass records its name when it runs; one named fails fails.
func pass(name string) passes.Pass[ran] {
	return passes.Pass[ran]{Name: name, Run: func(state *ran) error {
		if name == "fails" {
			return errors.New("the pass `fails` ran")
		}
		*state = append(*state, name)
		return nil
	}}
}

func named(names []string) []passes.Pass[ran] {
	var out []passes.Pass[ran]
	for _, name := range names {
		out = append(out, pass(name))
	}
	return out
}

// composition composes the case's passes as it says, then checks them or runs them, answering the names in order.
func composition(text json.RawMessage) (any, error) {
	var c struct {
		Passes     []string            `json:"passes"`
		Operations [][]json.RawMessage `json:"operations"`
		Run        bool                `json:"run"`
	}
	if err := json.Unmarshal(text, &c); err != nil {
		return nil, err
	}
	composed := passes.Passes[ran](named(c.Passes))
	for _, operation := range c.Operations {
		var verb, name string
		if err := errors.Join(json.Unmarshal(operation[0], &verb), json.Unmarshal(operation[1], &name)); err != nil {
			return nil, err
		}
		var names []string
		var with string
		if len(operation) > 2 && json.Unmarshal(operation[2], &names) != nil {
			if err := json.Unmarshal(operation[2], &with); err != nil {
				return nil, err
			}
		}
		switch verb {
		case "before":
			composed = composed.Before(name, named(names)...)
		case "after":
			composed = composed.After(name, named(names)...)
		case "replace":
			composed = composed.Replace(name, pass(with))
		case "without":
			composed = composed.Without(name)
		default:
			return nil, errors.New("no operation " + verb)
		}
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
	found, err := passes.Preserve(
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
