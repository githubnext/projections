package extractor

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"reflect"
	"slices"
	"strconv"
	"strings"
	"unicode/utf8"
)

// CanonicalJSON is v as RFC 8785 canonical JSON: object keys in UTF-16 code-unit order, numbers and strings as
// JavaScript's JSON.stringify writes them, no whitespace. These are the bytes the Engine hashes. v is anything
// encoding/json can encode; a non-finite number is an error.
func CanonicalJSON(v any) ([]byte, error) {
	value, err := plain(v)
	if err != nil {
		return nil, err
	}
	var buffer bytes.Buffer
	if err := canonical(&buffer, value); err != nil {
		return nil, err
	}
	return buffer.Bytes(), nil
}

// plain is v as encoding/json decodes it (nil, bool, json.Number, string, []any or map[string]any), converting
// only what isn't already one of those.
func plain(v any) (any, error) {
	switch value := v.(type) {
	case nil, bool, string, json.Number:
		return value, nil
	case float64:
		return finite(value)
	case int, int8, int16, int32, int64, uint, uint8, uint16, uint32, uint64:
		return json.Number(fmt.Sprint(value)), nil
	case []any:
		if value == nil {
			return nil, nil
		}
		out := make([]any, len(value))
		for i, item := range value {
			converted, err := plain(item)
			if err != nil {
				return nil, err
			}
			out[i] = converted
		}
		return out, nil
	case map[string]any:
		if value == nil {
			return nil, nil
		}
		out := make(map[string]any, len(value))
		for key, item := range value {
			converted, err := plain(item)
			if err != nil {
				return nil, err
			}
			out[key] = converted
		}
		return out, nil
	}
	// Everything else, float32 among them, is as encoding/json writes it.
	encoded, err := json.Marshal(v)
	if err != nil {
		return nil, err
	}
	decoder := json.NewDecoder(bytes.NewReader(encoded))
	decoder.UseNumber()
	var decoded any
	if err := decoder.Decode(&decoded); err != nil {
		return nil, err
	}
	return decoded, nil
}

// finite is f, or the shared message for a number JSON can't hold, naming it as JavaScript does.
func finite(f float64) (any, error) {
	switch {
	case math.IsNaN(f):
		return nil, errors.New(say(messageNumberNotFinite, "value", "NaN"))
	case math.IsInf(f, 1):
		return nil, errors.New(say(messageNumberNotFinite, "value", "Infinity"))
	case math.IsInf(f, -1):
		return nil, errors.New(say(messageNumberNotFinite, "value", "-Infinity"))
	}
	return f, nil
}

func canonical(buffer *bytes.Buffer, value any) error {
	switch v := value.(type) {
	case nil:
		buffer.WriteString("null")
	case bool:
		buffer.WriteString(strconv.FormatBool(v))
	case string:
		writeString(buffer, v)
	case float64:
		buffer.WriteString(number(v))
	case json.Number:
		f, err := strconv.ParseFloat(string(v), 64)
		if err != nil && !math.IsInf(f, 0) {
			return err
		}
		if _, err := finite(f); err != nil {
			return err
		}
		buffer.WriteString(number(f))
	case []any:
		buffer.WriteByte('[')
		for i, item := range v {
			if i > 0 {
				buffer.WriteByte(',')
			}
			if err := canonical(buffer, item); err != nil {
				return err
			}
		}
		buffer.WriteByte(']')
	case map[string]any:
		keys := make([]string, 0, len(v))
		for key := range v {
			keys = append(keys, key)
		}
		slices.SortFunc(keys, CompareUTF16)
		buffer.WriteByte('{')
		for i, key := range keys {
			if i > 0 {
				buffer.WriteByte(',')
			}
			writeString(buffer, key)
			buffer.WriteByte(':')
			if err := canonical(buffer, v[key]); err != nil {
				return err
			}
		}
		buffer.WriteByte('}')
	default:
		return fmt.Errorf("%s isn't a JSON value", reflect.TypeOf(value))
	}
	return nil
}

// number is f as JavaScript's Number.prototype.toString writes it, which RFC 8785 adopts: the shortest digits that
// read back as f, in plain notation from 1e-6 up to 1e21 and in exponent notation (1e+21, 1e-7) outside it.
func number(f float64) string {
	if f == 0 {
		return "0"
	}
	if magnitude := math.Abs(f); magnitude < 1e-6 || magnitude >= 1e21 {
		text := strconv.FormatFloat(f, 'e', -1, 64)
		mantissa, exponent, _ := strings.Cut(text, "e")
		sign, digits := exponent[:1], strings.TrimLeft(exponent[1:], "0")
		return mantissa + "e" + sign + digits
	}
	return strconv.FormatFloat(f, 'f', -1, 64)
}

// writeString writes s as JSON.stringify does: only quotes, backslashes and control characters escaped, the short
// escapes where JSON has them. Invalid UTF-8 is written as U+FFFD, as encoding/json does.
func writeString(buffer *bytes.Buffer, s string) {
	buffer.WriteByte('"')
	for i := 0; i < len(s); {
		r, size := utf8.DecodeRuneInString(s[i:])
		i += size
		switch r {
		case '"':
			buffer.WriteString(`\"`)
		case '\\':
			buffer.WriteString(`\\`)
		case '\b':
			buffer.WriteString(`\b`)
		case '\f':
			buffer.WriteString(`\f`)
		case '\n':
			buffer.WriteString(`\n`)
		case '\r':
			buffer.WriteString(`\r`)
		case '\t':
			buffer.WriteString(`\t`)
		default:
			if r < 0x20 {
				fmt.Fprintf(buffer, `\u%04x`, r)
			} else {
				buffer.WriteRune(r)
			}
		}
	}
	buffer.WriteByte('"')
}

// CompareUTF16 orders a and b by their UTF-16 code units, JavaScript's string order and the Engine's order of IDs.
// It differs from Go's byte order only between characters above U+FFFF and those from U+E000 to U+FFFF.
func CompareUTF16(a, b string) int {
	for a != "" && b != "" {
		left, leftSize := utf8.DecodeRuneInString(a)
		right, rightSize := utf8.DecodeRuneInString(b)
		if left != right {
			return int(firstUnit(left)) - int(firstUnit(right)) + compareWithin(left, right)
		}
		a, b = a[leftSize:], b[rightSize:]
	}
	return len(a) - len(b)
}

// firstUnit is r's first UTF-16 code unit: r itself, or its high surrogate.
func firstUnit(r rune) rune {
	if r > 0xFFFF {
		return 0xD800 + (r-0x10000)>>10
	}
	return r
}

// compareWithin breaks a tie between two characters with the same first unit, which are both above U+FFFF.
func compareWithin(left, right rune) int {
	if firstUnit(left) != firstUnit(right) {
		return 0
	}
	if left < right {
		return -1
	}
	return 1
}

// quoted is v as JSON, for messages, as the TypeScript and Python helpers name values.
func quoted(v any) string {
	text, err := CanonicalJSON(v)
	if err != nil {
		return fmt.Sprint(v)
	}
	return string(text)
}
