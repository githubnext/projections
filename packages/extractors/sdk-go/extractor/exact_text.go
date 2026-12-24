package extractor

import (
	"encoding/json"
	"math"
	"math/big"
	"regexp"
	"strconv"
)

// The canonical text of an exact number ("Exact numbers" in the extractions contract), which exact.go writes.

// safeInteger is the largest integer JavaScript holds exactly, Number.MAX_SAFE_INTEGER, as the Engine checks numbers
// against it.
const safeInteger = 1<<53 - 1

var (
	safeBig        = big.NewInt(safeInteger)
	integerPattern = regexp.MustCompile(`^-?[0-9]+$`)
	// exponentPattern is a double's text as an exact number writes it.
	exponentPattern = regexp.MustCompile(`^-?[1-9](\.[0-9]*[1-9])?e[+-](0|[1-9][0-9]*)$`)
)

// exactInteger is the canonical text of an integer past the safe range, or "" for one within it.
func exactInteger(integer *big.Int) string {
	if new(big.Int).Abs(integer).Cmp(safeBig) <= 0 {
		return ""
	}
	return integer.String()
}

// exactFloat is the canonical text of an integer-valued float past the safe range, in exponent form as ECMAScript's
// toExponential() writes it (1e+308, 9.223372036854776e+18), so it never shares a text with an integer; "" for any
// other float.
func exactFloat(float float64) string {
	if math.IsInf(float, 0) || math.IsNaN(float) || float != math.Trunc(float) || math.Abs(float) <= safeInteger {
		return ""
	}
	return strconv.FormatFloat(float, 'e', -1, 64)
}

// exactNumberText is the canonical text of a json.Number past the safe range, read by its grammar: digits are an
// integer's, anything else a float's; "" for one within it. A double's text in exponent form past the range, as a
// reader decodes an exact number to, is kept as it is, even one no float64 holds (1e+400) or writes (more digits than
// a double has).
func exactNumberText(number json.Number) string {
	text := string(number)
	if integerPattern.MatchString(text) {
		integer, ok := new(big.Int).SetString(text, 10)
		if !ok {
			return ""
		}
		return exactInteger(integer)
	}
	float, err := strconv.ParseFloat(text, 64)
	if exponentPattern.MatchString(text) && (err != nil || exactFloat(float) != "") {
		return text
	}
	if err != nil {
		return ""
	}
	return exactFloat(float)
}
