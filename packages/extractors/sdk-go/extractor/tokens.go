package extractor

// Token estimates: a port of the reference estimator (packages/tokens, Rust), which
// packages/schemas/fixtures/token-estimates.json holds this port to. A version's weight table decides everything an
// estimate depends on, and a version never changes, so an estimate pinned to one is the same in every release.

import (
	"encoding/json"
	"errors"
	"fmt"
	"sort"
	"strconv"
	"strings"
	"sync"
)

// TokenEstimate is an estimate, the range a real count is expected to fall in, and what made it.
type TokenEstimate struct {
	Estimate int64 `json:"estimate"`
	Low      int64 `json:"low"`
	High     int64 `json:"high"`
	// Estimator is the estimator's version.
	Estimator string `json:"estimator"`
	// Family is the family it estimated for.
	Family string `json:"family"`
}

// TokenSettings names the estimator version to estimate with, and which of its families (its default when empty).
type TokenSettings struct {
	Estimator string `json:"estimator"`
	Family    string `json:"family,omitempty"`
}

// TokenEstimators lists the token estimator versions this SDK ships, oldest first.
func TokenEstimators() []string {
	versions := make([]string, 0, len(tokenWeights))
	for version := range tokenWeights {
		versions = append(versions, version)
	}
	sort.Slice(versions, func(i, j int) bool {
		a, _ := strconv.Atoi(versions[i])
		b, _ := strconv.Atoi(versions[j])
		return a < b
	})
	return versions
}

// Costs are thousandths of a token, and ranges per mille of the estimate. All of it is int64, so the port gives the
// reference's answers on 32-bit targets too.
const milliPerToken int64 = 1000

// The tables every version has, in order; each script's table follows them, in the order of `scripts`.
var fixedTables = []string{"spaces", "newlines", "lower", "capitalized", "upper", "common", "prefix", "digits", "punct", "breaks", "cjk", "emoji"}

func tableIndex(name string) int {
	for i, table := range fixedTables {
		if table == name {
			return i
		}
	}
	panic("no table " + name)
}

// A character's class: a fixed one, or classScript plus the index of a letter's script in the table's `scripts`.
const (
	classUpper = iota
	classLower
	classDigit
	classSpace
	classBlank
	classNewline
	classPunct
	classCJK
	classEmoji
	classScript
)

var namedClasses = map[string]int{"digit": classDigit, "blank": classBlank, "newline": classNewline, "punct": classPunct, "cjk": classCJK, "emoji": classEmoji}

type tokenCosts struct {
	Lengths []int64 `json:"lengths"`
	Beyond  int64   `json:"beyond"`
}

type tokenRange struct {
	Low  int64 `json:"low"`
	High int64 `json:"high"`
}

type tokenFamily struct {
	name  string
	rng   *tokenRange
	spans []string
	costs []tokenCosts
}

type classRange struct{ first, last, class int }

type tokenEstimator struct {
	version       string
	scripts       []string
	other         int
	ranges        []classRange
	common        map[string]bool
	defaultFamily string
	families      map[string]*tokenFamily
}

var (
	estimatorsMu sync.Mutex
	estimators   = map[string]*tokenEstimator{}
)

// estimatorFor reads a version's weight table the first time it is used.
func estimatorFor(version string) (*tokenEstimator, error) {
	estimatorsMu.Lock()
	defer estimatorsMu.Unlock()
	if known, ok := estimators[version]; ok {
		return known, nil
	}
	text, ok := tokenWeights[version]
	if !ok {
		return nil, fmt.Errorf("unknown token estimator %s; expected one of %s", quote(version), strings.Join(TokenEstimators(), ", "))
	}
	var table struct {
		Default  string      `json:"default"`
		Scripts  []string    `json:"scripts"`
		Classes  [][3]string `json:"classes"`
		Common   string      `json:"common"`
		Families map[string]struct {
			Range  *tokenRange           `json:"range"`
			Spans  []string              `json:"spans"`
			Tables map[string]tokenCosts `json:"tables"`
		} `json:"families"`
	}
	if err := json.Unmarshal([]byte(text), &table); err != nil {
		return nil, fmt.Errorf("token estimator %s: %w", version, err)
	}
	parsed := &tokenEstimator{version: version, scripts: table.Scripts, defaultFamily: table.Default, common: map[string]bool{}, families: map[string]*tokenFamily{}}
	parsed.other = classScript + indexOf(table.Scripts, "other")
	for _, c := range table.Classes {
		first, _ := strconv.ParseInt(c[0], 16, 32)
		last, _ := strconv.ParseInt(c[1], 16, 32)
		class, named := namedClasses[c[2]]
		if !named {
			class = classScript + indexOf(table.Scripts, c[2])
		}
		parsed.ranges = append(parsed.ranges, classRange{int(first), int(last), class})
	}
	for _, word := range strings.Split(table.Common, " ") {
		if word != "" {
			parsed.common[word] = true
		}
	}
	names := append(append([]string{}, fixedTables...), table.Scripts...)
	for name, column := range table.Families {
		family := &tokenFamily{name: name, rng: column.Range, spans: column.Spans}
		for _, t := range names {
			family.costs = append(family.costs, column.Tables[t])
		}
		parsed.families[name] = family
	}
	estimators[version] = parsed
	return parsed, nil
}

func indexOf(values []string, value string) int {
	for i, v := range values {
		if v == value {
			return i
		}
	}
	return -1
}

func quote(s string) string {
	b, _ := json.Marshal(s)
	return string(b)
}

// cost is what a piece of length costs: nothing when empty, its entry, or the last entry and `beyond` per character
// past it.
func cost(c tokenCosts, length int) int64 {
	switch {
	case length == 0:
		return 0
	case length <= len(c.Lengths):
		return c.Lengths[length-1]
	}
	return c.Lengths[len(c.Lengths)-1] + c.Beyond*int64(length-len(c.Lengths))
}

func rounded(pieces []tokenPiece, family *tokenFamily, empty bool) int64 {
	if empty {
		return 0
	}
	var milli int64
	for _, piece := range pieces {
		for _, t := range piece.terms {
			milli += cost(family.costs[t.table], t.length)
		}
	}
	return max(1, (milli+milliPerToken/2)/milliPerToken)
}

func scaled(estimate int64, r tokenRange) (int64, int64) {
	low := max(estimate*r.Low/milliPerToken, min(estimate, 1))
	return low, (estimate*r.High + milliPerToken - 1) / milliPerToken
}

// EstimateTokens estimates how many tokens a language model counts in text, with the estimator version (and family)
// settings name: the estimate, the range a real count is expected to fall in, and the version and family that made
// it. The version is never implicit, so an estimate is the same in every release; [Request.EstimateTokens] takes it
// from the definition's `tokens`.
func EstimateTokens(text string, settings TokenSettings) (TokenEstimate, error) {
	e, err := estimatorFor(settings.Estimator)
	if err != nil {
		return TokenEstimate{}, err
	}
	name := settings.Family
	if name == "" {
		name = e.defaultFamily
	}
	column, ok := e.families[name]
	if !ok {
		known := make([]string, 0, len(e.families))
		for f := range e.families {
			known = append(known, f)
		}
		sort.Strings(known)
		return TokenEstimate{}, fmt.Errorf("unknown token family %s in estimator %s; expected one of %s", quote(name), e.version, strings.Join(known, ", "))
	}
	pieces := e.split(text)
	estimate := rounded(pieces, column, text == "")
	var low, high int64
	if column.rng != nil {
		low, high = scaled(estimate, *column.rng)
	} else {
		for i, f := range column.spans {
			spanned := e.families[f]
			l, h := scaled(rounded(pieces, spanned, text == ""), *spanned.rng)
			if i == 0 || l < low {
				low = l
			}
			high = max(high, h)
		}
	}
	return TokenEstimate{Estimate: estimate, Low: low, High: high, Estimator: e.version, Family: name}, nil
}

// EstimateTokens estimates how many tokens a language model counts in text, with the estimator version and family the
// definition's `tokens` names (a nonempty family overrides its family). A definition without `tokens` is an error:
// the version is never implicit, so an extraction's estimates are the same in every release.
func (r *Request) EstimateTokens(text, family string) (TokenEstimate, error) {
	settings, _ := r.Definition()["tokens"].(map[string]any)
	version, _ := settings["estimator"].(string)
	if version == "" {
		return TokenEstimate{}, errors.New(`EstimateTokens needs the definition to name a token estimator: add "tokens": {"estimator": "1"} to it`)
	}
	if family == "" {
		family, _ = settings["family"].(string)
	}
	return EstimateTokens(text, TokenSettings{Estimator: version, Family: family})
}
