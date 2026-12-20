package pipeline

import (
	"bytes"
	"encoding/json"
	"fmt"
	"reflect"

	"github.com/githubnext/projections/packages/extractors/sdk-go/extractor"
)

// snapshot is a copy of e that shares nothing mutable with it, each value keeping its Go type (a []string in Data stays
// one), so neither run can change what Preserve compares. It fails for what JSON can't hold, such as a cycle.
func snapshot(e extractor.Extraction) (extractor.Extraction, error) {
	if _, err := json.Marshal(e); err != nil {
		return e, err
	}
	copied, err := (&copier{seen: map[copyKey]reflect.Value{}}).copy(reflect.ValueOf(e))
	if err != nil {
		return e, err
	}
	return copied.Interface().(extractor.Extraction), nil
}

// detached is a copy of an item that shares nothing mutable with the extractions Preserve returns, for an Equivalent. It
// fails for an item holding a value it can only share, since an extension could have changed that value in both.
func detached(item any) (any, error) {
	c := &copier{seen: map[copyKey]reflect.Value{}}
	copied, err := c.copy(reflect.ValueOf(item))
	if err != nil {
		return nil, err
	}
	if c.shared != nil {
		return nil, fmt.Errorf("An Equivalent can't compare an item holding a %s: its JSON doesn't read back, so it can't be copied", c.shared)
	}
	return copied.Interface(), nil
}

// copyKey names a pointer, map or slice already copied, so a value reached twice, or through a cycle, is copied once.
type copyKey struct {
	kind    reflect.Type
	address uintptr
	length  int
}

// copier deep-copies a value, remembering what it has copied.
type copier struct {
	seen map[copyKey]reflect.Value
	// shared is the type of the first value it kept as it is, unable to copy it.
	shared reflect.Type
}

func (c *copier) copy(v reflect.Value) (reflect.Value, error) {
	switch v.Kind() {
	case reflect.Interface:
		if v.IsNil() {
			return v, nil
		}
		inner, err := c.copy(v.Elem())
		out := reflect.New(v.Type()).Elem()
		if err == nil {
			out.Set(inner)
		}
		return out, err
	case reflect.Pointer, reflect.Map, reflect.Slice:
		return c.reference(v)
	case reflect.Array:
		out := reflect.New(v.Type()).Elem()
		return out, c.elements(v, out)
	case reflect.Struct:
		return c.structure(v)
	case reflect.Func, reflect.Chan, reflect.UnsafePointer:
		// Code or state no copy can detach: a marshaler that reads through it sees the same either side.
		if !v.IsNil() && c.shared == nil {
			c.shared = v.Type()
		}
		return v, nil
	default:
		return v, nil
	}
}

// reference copies a pointer, map or slice, or returns the copy already made of it.
func (c *copier) reference(v reflect.Value) (reflect.Value, error) {
	if v.IsNil() {
		return v, nil
	}
	key := copyKey{kind: v.Type(), address: v.Pointer()}
	if v.Kind() == reflect.Slice {
		key.length = v.Len()
	}
	if copied, ok := c.seen[key]; ok {
		return copied, nil
	}
	switch v.Kind() {
	case reflect.Pointer:
		// Converted back, so a named pointer type (type Ref *Node) stays one.
		out := reflect.New(v.Type().Elem()).Convert(v.Type())
		c.seen[key] = out
		inner, err := c.copy(v.Elem())
		if err == nil {
			out.Elem().Set(inner)
		}
		return out, err
	case reflect.Map:
		out := reflect.MakeMap(v.Type())
		c.seen[key] = out
		for entry := v.MapRange(); entry.Next(); {
			copiedKey, err := c.copy(entry.Key())
			if err != nil {
				return out, err
			}
			value, err := c.copy(entry.Value())
			if err != nil {
				return out, err
			}
			out.SetMapIndex(copiedKey, value)
		}
		return out, nil
	default:
		out := reflect.MakeSlice(v.Type(), v.Len(), v.Len())
		c.seen[key] = out
		return out, c.elements(v, out)
	}
}

func (c *copier) elements(v, out reflect.Value) error {
	for i := range v.Len() {
		item, err := c.copy(v.Index(i))
		if err != nil {
			return err
		}
		out.Index(i).Set(item)
	}
	return nil
}

// structure copies a struct field by field. Its unexported state can't be set, so it's kept as it is and the struct
// counts as shared, unless the struct is all unexported state (a big.Int) and its JSON reads back as the same JSON,
// which is all an extraction keeps of it: then it's copied through that.
func (c *copier) structure(v reflect.Value) (reflect.Value, error) {
	out := reflect.New(v.Type()).Elem()
	if !anyExported(v.Type()) {
		if decoded, ok := throughJSON(v); ok {
			return decoded, nil
		}
	}
	out.Set(v)
	for i := range v.NumField() {
		if !out.Field(i).CanSet() {
			if c.shared == nil {
				c.shared = v.Type()
			}
			continue
		}
		field, err := c.copy(v.Field(i))
		if err != nil {
			return out, err
		}
		out.Field(i).Set(field)
	}
	return out, nil
}

// throughJSON is v decoded from its JSON, when that reads back as the same JSON text.
func throughJSON(v reflect.Value) (reflect.Value, bool) {
	// Addressable, so a marshaler or decoder with a pointer receiver runs.
	given := reflect.New(v.Type())
	given.Elem().Set(v)
	text, err := json.Marshal(given.Interface())
	if err != nil {
		return v, false
	}
	decoded := reflect.New(v.Type())
	if json.Unmarshal(text, decoded.Interface()) != nil {
		return v, false
	}
	again, err := json.Marshal(decoded.Interface())
	if err != nil || !bytes.Equal(again, text) {
		return v, false
	}
	return decoded.Elem(), true
}

// anyExported reports whether the struct type t has an exported field.
func anyExported(t reflect.Type) bool {
	for i := range t.NumField() {
		if t.Field(i).IsExported() {
			return true
		}
	}
	return false
}
