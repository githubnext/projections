package main

import (
	"encoding/json"
	"errors"
	"slices"
	"strings"

	"github.com/githubnext/projections/packages/extractors/sdk-go/extractor/pipeline"
)

// declared is a guarantees case's stage: a name, or {name, gives, needs, checks}, with, for each guarantee it gives
// with a check, the stage whose having run makes it hold.
type declared struct {
	Name   string            `json:"name"`
	Gives  []string          `json:"gives"`
	Needs  []string          `json:"needs"`
	Checks map[string]string `json:"checks"`
}

func (d *declared) UnmarshalJSON(text []byte) error {
	if json.Unmarshal(text, &d.Name) == nil {
		return nil
	}
	type fields declared
	return json.Unmarshal(text, (*fields)(d))
}

// guarantee is the guarantee whose value is value, as d gives or needs it: checked when d's checks name the stage whose
// having run makes it hold.
func (d declared) guarantee(value string) (pipeline.Guarantee[ran], error) {
	extractor, name, ok := strings.Cut(value, "/guarantee/")
	if !ok {
		return pipeline.Guarantee[ran]{}, errors.New(value + " isn't a guarantee's value")
	}
	guarantee, err := pipeline.NewGuarantee[ran](extractor, name)
	if err != nil {
		return guarantee, err
	}
	holder, checked := d.Checks[value]
	if !checked {
		return guarantee, nil
	}
	return guarantee.Checked(func(state *ran) bool { return slices.Contains(*state, holder) }), nil
}

// guarantees is the guarantees whose values are values, as d gives or needs them.
func (d declared) guarantees(values []string) ([]pipeline.Guarantee[ran], error) {
	var out []pipeline.Guarantee[ran]
	for _, value := range values {
		guarantee, err := d.guarantee(value)
		if err != nil {
			return nil, err
		}
		out = append(out, guarantee)
	}
	return out, nil
}

// stage is d as a stage that records its name when it runs (stage's), giving and needing what it declares.
func (d declared) stage() (pipeline.Stage[ran], error) {
	out := stage(d.Name)
	var err, needed error
	out.Gives, err = d.guarantees(d.Gives)
	out.Needs, needed = d.guarantees(d.Needs)
	return out, errors.Join(err, needed)
}

// declaredStages is each of ds as a stage.
func declaredStages(ds []declared) ([]pipeline.Stage[ran], error) {
	var out []pipeline.Stage[ran]
	for _, d := range ds {
		made, err := d.stage()
		if err != nil {
			return nil, err
		}
		out = append(out, made)
	}
	return out, nil
}

// guarantees answers a guarantees case (decision 0231): a guarantee's value, or a pipeline whose stages need and give
// guarantees, composed, then checked or run as a composition case is.
func guarantees(text json.RawMessage) (any, error) {
	var c struct {
		Guarantee  []string            `json:"guarantee"`
		Stages     []declared          `json:"stages"`
		Operations [][]json.RawMessage `json:"operations"`
		Run        bool                `json:"run"`
	}
	if err := json.Unmarshal(text, &c); err != nil {
		return nil, err
	}
	if c.Guarantee != nil {
		guarantee, err := pipeline.NewGuarantee[ran](c.Guarantee[0], c.Guarantee[1])
		if err != nil {
			return nil, err
		}
		return guarantee.Value(), nil
	}
	stages, err := declaredStages(c.Stages)
	if err != nil {
		return nil, err
	}
	composed := pipeline.Pipeline[ran](stages)
	for _, operation := range c.Operations {
		if composed, err = operate(composed, operation); err != nil {
			return nil, err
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

// operate is composed with operation, [verb, name, stages or stage], applied.
func operate(composed pipeline.Pipeline[ran], operation []json.RawMessage) (pipeline.Pipeline[ran], error) {
	var verb, name string
	if err := errors.Join(json.Unmarshal(operation[0], &verb), json.Unmarshal(operation[1], &name)); err != nil {
		return nil, err
	}
	var added []declared
	var with declared
	if len(operation) > 2 && json.Unmarshal(operation[2], &added) != nil {
		if err := json.Unmarshal(operation[2], &with); err != nil {
			return nil, err
		}
	}
	stages, err := declaredStages(added)
	if err != nil {
		return nil, err
	}
	switch verb {
	case "before":
		return composed.Before(name, stages...), nil
	case "after":
		return composed.After(name, stages...), nil
	case "replace":
		replacement, err := with.stage()
		if err != nil {
			return nil, err
		}
		return composed.Replace(name, replacement), nil
	case "without":
		return composed.Without(name), nil
	default:
		return nil, errors.New("no operation " + verb)
	}
}
