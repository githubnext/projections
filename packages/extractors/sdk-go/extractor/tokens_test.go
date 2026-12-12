package extractor

import (
	"encoding/json"
	"os"
	"reflect"
	"strings"
	"testing"
)

// The token estimator's shared cases (packages/schemas/fixtures/token-estimates.json): the reference's answers, which
// this port must give exactly.
func TestTokenEstimatesMatchTheReference(t *testing.T) {
	data, err := os.ReadFile("../../../schemas/fixtures/token-estimates.json")
	if err != nil {
		t.Fatal(err)
	}
	var fixture struct {
		Cases []struct {
			ID        string          `json:"id"`
			Text      string          `json:"text"`
			Estimator string          `json:"estimator"`
			Family    string          `json:"family"`
			Expected  *TokenEstimate  `json:"expected"`
			Pieces    json.RawMessage `json:"pieces"`
			Error     string          `json:"error"`
		} `json:"cases"`
	}
	if err := json.Unmarshal(data, &fixture); err != nil {
		t.Fatal(err)
	}
	for _, c := range fixture.Cases {
		t.Run(c.ID, func(t *testing.T) {
			got, err := EstimateTokens(c.Text, TokenSettings{Estimator: c.Estimator, Family: c.Family})
			if c.Error != "" {
				if err == nil || err.Error() != c.Error {
					t.Fatalf("got %v, want error %q", err, c.Error)
				}
				return
			}
			if err != nil || got != *c.Expected {
				t.Fatalf("got %+v, %v; want %+v", got, err, *c.Expected)
			}
			if c.Pieces != nil {
				e, _ := estimatorFor(c.Estimator)
				names := append(append([]string{}, fixedTables...), e.scripts...)
				var pieces []any
				for _, p := range e.split(c.Text) {
					terms := []any{}
					for _, term := range p.terms {
						terms = append(terms, []any{names[term.table], float64(term.length)})
					}
					pieces = append(pieces, []any{p.text, terms})
				}
				var want []any
				_ = json.Unmarshal(c.Pieces, &want)
				if len(want) == 0 && len(pieces) == 0 {
					return
				}
				if !reflect.DeepEqual(pieces, want) {
					t.Fatalf("pieces %v, want %v", pieces, want)
				}
			}
		})
	}
}

// A long text's thousandths of a token pass 2^31, which 32-bit int arithmetic would wrap.
func TestALongTextsCostDoesNotWrap(t *testing.T) {
	got, err := EstimateTokens(strings.Repeat("W", 1_400_000), TokenSettings{Estimator: "1", Family: "claude"})
	if err != nil || got.Estimate < 1_000_000 {
		t.Fatalf("got %+v, %v", got, err)
	}
}

func TestARequestEstimatesWithItsDefinitionsEstimator(t *testing.T) {
	r := &Request{Projection: Projection{Definition: map[string]any{"tokens": map[string]any{"estimator": "1", "family": "claude"}}}}
	got, err := r.EstimateTokens("Hello there", "")
	want, _ := EstimateTokens("Hello there", TokenSettings{Estimator: "1", Family: "claude"})
	if err != nil || got != want {
		t.Fatalf("got %+v, %v; want %+v", got, err, want)
	}
	if _, err := (&Request{}).EstimateTokens("x", ""); err == nil {
		t.Fatal("a definition without tokens estimated")
	}
}
