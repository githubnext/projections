// Package respelled writes the empty interface as any, and Encode now takes a string.
package respelled

// Values is a list of anything.
type Values = []any

// Events carries anything.
type Events chan any

// Store keeps anything by key.
type Store struct {
	Items []any
	Index map[string]any
}

// Put stores a value.
func (s *Store) Put(key string, value any) error { return nil }

// Handler handles anything.
type Handler interface {
	Handle(event any) any
}

// Default is the default value.
var Default any

// Get reads a value.
func Get[T any](key string) (T, bool) {
	var zero T
	return zero, false
}

// Encode encodes a value.
func Encode(value string) ([]byte, error) { return nil, nil }

// Tagged takes a struct whose tag names any as text: changing the tag changes the type.
func Tagged(value struct {
	Name string `json:"any"`
}) {
}

// List is a generic alias of a slice.
type List[T any] = []T

// Pick takes a list of anything.
func Pick(values List[any]) {}

// Flatten takes slices of anything, through an abbreviated constraint.
func Flatten[S ~[]any](values S) {}
