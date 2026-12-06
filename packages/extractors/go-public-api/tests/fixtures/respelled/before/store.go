// Package respelled writes the empty interface as interface{}; the after side writes it as any.
package respelled

// Values is a list of anything.
type Values = []interface{}

// Events carries anything.
type Events chan interface{}

// Store keeps anything by key.
type Store struct {
	Items []interface{}
	Index map[string]interface{}
}

// Put stores a value.
func (s *Store) Put(key string, value interface{}) error { return nil }

// Handler handles anything.
type Handler interface {
	Handle(event interface{}) interface{}
}

// Default is the default value.
var Default interface{}

// Get reads a value.
func Get[T interface{}](key string) (T, bool) {
	var zero T
	return zero, false
}

// Encode encodes a value.
func Encode(value interface{}) ([]byte, error) { return nil, nil }

// Tagged takes a struct whose tag names interface{} as text: changing the tag changes the type.
func Tagged(value struct {
	Name string `json:"interface{}"`
}) {
}

// List is a generic alias of a slice.
type List[T any] = []T

// Pick takes a list of anything.
func Pick(values List[interface{}]) {}

// Flatten takes slices of anything, through an abbreviated constraint.
func Flatten[S ~[]interface{}](values S) {}
