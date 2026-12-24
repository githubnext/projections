package extractor

import (
	"encoding"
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

// reflected writes a value by its kind: numbers of every width, and maps, slices and arrays of any element type. A
// value encoding/json writes its own way (a marshaler, a struct, a map with other keys) is written as encoding/json
// writes it ([writer.marshaled]); anything else (a string, a bool) as it is.
func (w *writer) reflected(of reflect.Value, value any) any {
	if marshals(of.Type()) || of.Kind() == reflect.Struct {
		return w.marshaled(value)
	}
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
			return w.marshaled(value)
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

// marshals is whether encoding/json writes a type with its own method: a json.Marshaler or an
// encoding.TextMarshaler, on the type or on a pointer to it (json.RawMessage, time.Time, one only a pointer has).
func marshals(of reflect.Type) bool {
	for _, kind := range []reflect.Type{of, reflect.PointerTo(of)} {
		if kind.Implements(jsonMarshaler) || kind.Implements(textMarshaler) {
			return true
		}
	}
	return false
}

var (
	jsonMarshaler = reflect.TypeFor[json.Marshaler]()
	textMarshaler = reflect.TypeFor[encoding.TextMarshaler]()
)

// marshaled writes a value as encoding/json writes it, read back with every number its text, then walked. One with
// nothing to write is kept as it is, so Write writes it as before, its error included.
func (w *writer) marshaled(value any) any {
	text, err := marshal(value)
	var generic any
	if err != nil || decodeNumbers(text, &generic) != nil {
		return value
	}
	inner := &writer{escaping: w.escaping}
	walked := inner.value(generic)
	if !inner.declared {
		return value
	}
	w.declared = true
	return walked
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
