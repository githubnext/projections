package extractor

import (
	"encoding/json"
	"math"
	"math/big"
	"reflect"
	"regexp"
	"slices"
	"strconv"
	"strings"
)

// The writer for numbers past JavaScript's safe-integer range and the objects that look like the form it writes them
// in ("Exact numbers" and "Reserved forms" in the extractions contract), and the reader that reads them back.

// exactNumber is the reserved name of an exact number, and reservedForms the field an extraction declares it in.
const (
	exactNumber   = "exactNumber"
	reservedForms = "reservedForms"
)

// safeInteger is the largest integer JavaScript holds exactly, Number.MAX_SAFE_INTEGER, as the Engine checks numbers
// against it.
const safeInteger = 1<<53 - 1

var (
	safeBig        = big.NewInt(safeInteger)
	integerPattern = regexp.MustCompile(`^-?[0-9]+$`)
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
// integer's, anything else a float's; "" for one within it.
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
	if err != nil {
		return ""
	}
	return exactFloat(float)
}

// collides is whether a key is exactNumber after zero or more ~.
func collides(key string) bool {
	return strings.TrimLeft(key, "~") == exactNumber
}

// writer writes one extraction's free-form data: whether it escapes (one already written doesn't), and whether it
// escaped or wrote any.
type writer struct {
	escaping, declared bool
}

// fields writes each value of fields, never fields itself: an item's data and the metadata aren't forms.
func (w *writer) fields(fields map[string]any) map[string]any {
	if fields == nil {
		return nil
	}
	written := make(map[string]any, len(fields))
	for key, value := range fields {
		written[key] = w.value(value)
	}
	return written
}

func (w *writer) exact(text string) any {
	w.declared = true
	return map[string]any{exactNumber: text}
}

func (w *writer) value(value any) any {
	switch number := value.(type) {
	case nil:
		return nil
	case json.Number:
		if text := exactNumberText(number); text != "" {
			return w.exact(text)
		}
		return number
	case *big.Int:
		if number == nil {
			return nil
		}
		if text := exactInteger(number); text != "" {
			return w.exact(text)
		}
		return json.Number(number.String())
	case big.Int:
		return w.value(&number)
	}
	return w.reflected(reflect.ValueOf(value), value)
}

// reflected writes a value by its kind: numbers of every width, and maps, slices and arrays of any element type.
// Anything else (a string, a bool, a struct) is written as it is.
func (w *writer) reflected(of reflect.Value, value any) any {
	switch of.Kind() {
	case reflect.Int, reflect.Int8, reflect.Int16, reflect.Int32, reflect.Int64:
		if text := exactInteger(big.NewInt(of.Int())); text != "" {
			return w.exact(text)
		}
	case reflect.Uint, reflect.Uint8, reflect.Uint16, reflect.Uint32, reflect.Uint64, reflect.Uintptr:
		if text := exactInteger(new(big.Int).SetUint64(of.Uint())); text != "" {
			return w.exact(text)
		}
	case reflect.Float32, reflect.Float64:
		if text := exactFloat(of.Float()); text != "" {
			return w.exact(text)
		}
	case reflect.Pointer, reflect.Interface:
		if of.IsNil() {
			return value
		}
		return w.value(of.Elem().Interface())
	case reflect.Map:
		if of.Type().Key().Kind() != reflect.String {
			return value
		}
		return w.object(of)
	case reflect.Slice, reflect.Array:
		if of.Kind() == reflect.Slice && (of.IsNil() || of.Type().Elem().Kind() == reflect.Uint8) {
			return value
		}
		items := make([]any, of.Len())
		for index := range items {
			items[index] = w.value(of.Index(index).Interface())
		}
		return items
	}
	return value
}

// object writes a map: a one-key map whose key is exactNumber after any ~ escaped with one more ~, whatever its
// value, and every value written.
func (w *writer) object(of reflect.Value) any {
	if of.IsNil() {
		return of.Interface()
	}
	written := make(map[string]any, of.Len())
	iterator := of.MapRange()
	for iterator.Next() {
		key := iterator.Key().String()
		if w.escaping && of.Len() == 1 && collides(key) {
			w.declared = true
			key = "~" + key
		}
		written[key] = w.value(iterator.Value().Interface())
	}
	return written
}

// written is e as the Engine holds it: in its items' data and its metadata, each one-key object whose key is
// exactNumber after any ~ escaped with one more ~, then each number past JavaScript's safe-integer range (an integer
// of any width, a *big.Int, an integer-valued float, or a json.Number by its grammar) as an exact number,
// {"exactNumber": "<text>"}. It declares exactNumber in ReservedForms when it escaped or wrote any; one that declares
// it already is escaped already, so only its numbers are written. It doesn't change e.
func written(e Extraction) Extraction {
	w := &writer{escaping: !slices.Contains(e.ReservedForms, exactNumber)}
	entities := make([]Entity, len(e.Entities))
	for index, entity := range e.Entities {
		entity.Data = w.fields(entity.Data)
		entities[index] = entity
	}
	relationships := make([]Relationship, len(e.Relationships))
	for index, relationship := range e.Relationships {
		relationship.Data = w.fields(relationship.Data)
		relationships[index] = relationship
	}
	e.Entities, e.Relationships, e.Metadata = entities, relationships, w.fields(e.Metadata)
	if w.declared && w.escaping {
		e.ReservedForms = append(slices.Clone(e.ReservedForms), exactNumber)
	}
	return e
}

// decoded is value as an extractor holds it, read back from what a writer wrote (a generated value the generation
// store replays, or the inputs of a definition that declares its reserved forms): each exact number as a json.Number
// of its text, which Write writes back as it was, and each escaped key with one ~ less.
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
			return json.Number(text)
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

// declares is whether a definition or an extraction's reservedForms declares exactNumber.
func declares(names any) bool {
	list, _ := names.([]any)
	for _, name := range list {
		if name == exactNumber {
			return true
		}
	}
	return false
}
