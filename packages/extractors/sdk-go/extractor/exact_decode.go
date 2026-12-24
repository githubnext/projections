package extractor

import (
	"encoding/json"
	"strings"
)

// The reader for what the exact-number writer (exact.go) wrote: a generated value the generation store replays, and
// the inputs of a definition that declares its reserved forms.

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
