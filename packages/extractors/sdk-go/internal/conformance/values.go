package main

import (
	"bytes"
	"encoding/json"
	"math"

	"github.com/githubnext/projections/packages/extractors/sdk-go/extractor"
)

// files lists the files of the revision the case's request names.
func files(text json.RawMessage) (any, error) {
	var c struct {
		Request json.RawMessage `json:"request"`
	}
	if err := json.Unmarshal(text, &c); err != nil {
		return nil, err
	}
	request, err := extractor.ReadRequest(bytes.NewReader(c.Request))
	if err != nil {
		return nil, err
	}
	return request.Files()
}

// nonFinite is the number a canonical case names: NaN, Infinity or -Infinity.
func nonFinite(name string) float64 {
	switch name {
	case "Infinity":
		return math.Inf(1)
	case "-Infinity":
		return math.Inf(-1)
	}
	return math.NaN()
}

// withNonFinite is value with number in place of every "@nonFinite".
func withNonFinite(value any, number float64) any {
	switch v := value.(type) {
	case string:
		if v == "@nonFinite" {
			return number
		}
	case []any:
		out := make([]any, len(v))
		for i, item := range v {
			out[i] = withNonFinite(item, number)
		}
		return out
	case map[string]any:
		out := make(map[string]any, len(v))
		for key, item := range v {
			out[key] = withNonFinite(item, number)
		}
		return out
	}
	return value
}

// canonical writes the case's value as canonical JSON.
func canonical(text json.RawMessage) (any, error) {
	var c struct {
		Value     json.RawMessage `json:"value"`
		NonFinite string          `json:"nonFinite"`
	}
	if err := json.Unmarshal(text, &c); err != nil {
		return nil, err
	}
	value, err := raw(c.Value)
	if err != nil {
		return nil, err
	}
	written, err := extractor.CanonicalJSON(withNonFinite(value, nonFinite(c.NonFinite)))
	if err != nil {
		return nil, err
	}
	return string(written), nil
}

// generations makes the case's basis and its digest and, with a store, finds the value stored for its path.
func generations(text json.RawMessage) (any, error) {
	var c struct {
		Parts    map[string]any   `json:"parts"`
		Verbatim []string         `json:"verbatim"`
		Path     string           `json:"path"`
		Request  *json.RawMessage `json:"request"`
	}
	decoder := json.NewDecoder(bytes.NewReader(text))
	decoder.UseNumber()
	if err := decoder.Decode(&c); err != nil {
		return nil, err
	}
	var options []extractor.BasisOption
	if c.Verbatim != nil {
		options = append(options, extractor.Verbatim(append([]string{"model"}, c.Verbatim...)...))
	}
	basis, err := extractor.NewBasis(c.Parts, options...)
	if err != nil {
		return nil, err
	}
	answer := map[string]any{"basis": basis, "digest": extractor.BasisDigest(basis)}
	if c.Request == nil {
		return answer, nil
	}
	var request extractor.Request
	if err := json.Unmarshal(*c.Request, &request); err != nil {
		return nil, err
	}
	answer["stored"] = nil
	if stored, ok := extractor.LoadGenerations(&request).Get(c.Path, basis); ok {
		if answer["stored"], err = raw(stored); err != nil {
			return nil, err
		}
	}
	return answer, nil
}
