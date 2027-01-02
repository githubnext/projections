package extractor

import (
	"encoding/json"
	"math"
	"reflect"
	"strconv"
	"strings"
)

// The reader for what the exact-number writer (exact.go) wrote: a generated value the generation store replays, and a
// written extraction ([ReadWritten]).

// heldNumber is a double's text an exact number held that no float64 writes (1e+400, or more digits than a double
// has), as the reader gives it: encoding/json writes it as that number, and Write writes its text back unchanged.
type heldNumber string

// MarshalJSON writes the number's text.
func (h heldNumber) MarshalJSON() ([]byte, error) { return []byte(h), nil }

// String is the number's text.
func (h heldNumber) String() string { return string(h) }

// Float64 is the nearest float64, as json.Number gives it.
func (h heldNumber) Float64() (float64, error) { return strconv.ParseFloat(string(h), 64) }

// exactValue is the number an exact number's text holds, as a json.Number of that text, and false for text that isn't
// canonical ("n/a", "007", "1E+20"), which holds no number.
func exactValue(text string) (any, bool) {
	if canonicalInteger.MatchString(text) || exponentPattern.MatchString(text) {
		return json.Number(text), true
	}
	return nil, false
}

// heldOrNumber is number as Generate gives it in an untyped value: a heldNumber when it is a double's text no float64
// writes (1e+400, 1e-400, or more digits than a double has), which only an exact number a writer wrote holds; number
// itself otherwise, a plain 1e-7 or 1.5e+0 included.
func heldOrNumber(number json.Number) any {
	text := string(number)
	if !exponentPattern.MatchString(text) {
		return number
	}
	if float, err := strconv.ParseFloat(text, 64); err != nil || math.IsInf(float, 0) || exponentText(float) != text {
		return heldNumber(text)
	}
	return number
}

// exponentText is float in exponent form as ECMAScript's toExponential() writes it, whatever its magnitude: its
// shortest round-trip digits and an exponent without leading zeros (1e-7, 1.5e+0, 1e+308).
func exponentText(float float64) string {
	mantissa, exponent, _ := strings.Cut(strconv.FormatFloat(float, 'e', -1, 64), "e")
	digits := strings.TrimLeft(exponent[1:], "0")
	if digits == "" {
		digits = "0"
	}
	return mantissa + "e" + exponent[:1] + digits
}

// decoded is value as an extractor holds it, read back from what a writer wrote: each exact number as a json.Number of
// its text ([exactValue]), which Write writes back as it was, and each escaped key with one ~ less. An exactNumber
// object whose text isn't canonical is an ordinary object.
func decoded(value any) any {
	switch value := value.(type) {
	case []any:
		items := make([]any, len(value))
		for index, item := range value {
			items[index] = decoded(item)
		}
		return items
	case map[string]any:
		if text, ok := value[exactNumber].(string); ok && len(value) == 1 {
			if number, ok := exactValue(text); ok {
				return number
			}
		}
		plain := make(map[string]any, len(value))
		for key, item := range value {
			if len(value) == 1 && strings.HasPrefix(key, "~") && collides(key) {
				key = key[1:]
			}
			plain[key] = decoded(item)
		}
		return plain
	}
	return value
}

// ReadWritten reads the extraction text holds, which [Write] or another SDK's writer wrote, as its extractor held it:
// in its items' Data and its Metadata, each exact number is the number it is, and each object escaped with ~ loses one.
// Numbers are as [Generate] gives them in an untyped value: a float64 within JavaScript's safe-integer range, and past
// it a json.Number of its text, or a value that writes its text back when it is a double's text no float64 writes. An
// extractor that replays an extraction reads it with this, so that [Write] writes it again as it was. text is the
// extraction's JSON: of a saved document, its extraction; of an extractor's output, all but its warnings. Its
// correspondence, which the runner writes and extractors don't, isn't read: Extraction has no field for it.
func ReadWritten(text []byte) (Extraction, error) {
	var e Extraction
	if err := json.Unmarshal(text, &e); err != nil {
		return Extraction{}, err
	}
	for index := range e.Entities {
		e.Entities[index].Data = decodedFields(e.Entities[index].Data)
	}
	for index := range e.Relationships {
		e.Relationships[index].Data = decodedFields(e.Relationships[index].Data)
	}
	e.Metadata = decodedFields(e.Metadata)
	return e, nil
}

// decodedFields is each value of fields decoded ([decoded]) with its numbers as Generate gives them ([plainNumbers]),
// never fields itself: an item's data and the metadata aren't forms.
func decodedFields(fields map[string]any) map[string]any {
	if fields == nil {
		return nil
	}
	plain := make(map[string]any, len(fields))
	for key, value := range fields {
		plain[key] = decoded(value)
	}
	plainNumbers(reflect.ValueOf(plain))
	return plain
}
