package pipeline

import (
	"errors"
	"slices"

	"github.com/githubnext/projections/packages/extractors/sdk-go/extractor"
)

// Composition is what Preserve found: both extractions, normalized, and the IDs of the items the extension adds, in
// order.
type Composition struct {
	BuiltIn    extractor.Extraction
	Extraction extractor.Extraction
	Added      []string
}

// Equivalent reports whether an extension's item (an extractor.Entity or extractor.Relationship) is the built-in's,
// for a built-in that documents an exception to exact preservation.
type Equivalent func(before, after any) bool

// Preserve runs builtIn and extend (twice), each a fresh extraction of the same input, and fails unless the extension
// builds on the built-in rather than changing what it finds: it keeps every built-in item unchanged (or, with
// equivalent, equivalent), keeps its schema, draws the same extraction when run again, and both draw a well-formed one
// (extractor.Normalize, with every relationship's endpoints drawn).
func Preserve(builtIn, extend func() (extractor.Extraction, error), equivalent Equivalent) (Composition, error) {
	before, err := builtIn()
	if err != nil {
		return Composition{}, err
	}
	if before, err = drawn(before); err != nil {
		return Composition{}, err
	}
	// The built-in's extraction as it was, a copy sharing nothing with its run, which the extension could change.
	if before, err = snapshot(before); err != nil {
		return Composition{}, err
	}
	kept := map[string]string{}
	for _, entity := range before.Entities {
		if kept[entity.ID], err = canonical(entity); err != nil {
			return Composition{}, err
		}
	}
	for _, relationship := range before.Relationships {
		if kept[relationship.ID], err = canonical(relationship); err != nil {
			return Composition{}, err
		}
	}
	extended, err := extend()
	if err != nil {
		return Composition{}, err
	}
	if schema(before) != schema(extended) {
		return Composition{}, errors.New(messageExtensionChangedSchema)
	}
	if extended, err = drawn(extended); err != nil {
		return Composition{}, err
	}
	// The extension's first run as it was, a copy sharing nothing with the second run, which could change it.
	if extended, err = snapshot(extended); err != nil {
		return Composition{}, err
	}
	first, err := canonical(extended)
	if err != nil {
		return Composition{}, err
	}
	// Each item of the first run as JSON text now, before the second run could change what the copy still shares.
	drew, err := texts(extended)
	if err != nil {
		return Composition{}, err
	}
	again, err := extend()
	if err != nil {
		return Composition{}, err
	}
	if again, err = drawn(again); err != nil {
		return Composition{}, err
	}
	second, err := canonical(again)
	if err != nil {
		return Composition{}, err
	}
	if second != first {
		return Composition{}, errors.New(messageExtensionNotDeterministic)
	}
	if err := preserved(before, extended, kept, drew, equivalent); err != nil {
		return Composition{}, err
	}
	added := []string{}
	for _, id := range ids(extended) {
		if _, ok := kept[id]; !ok {
			added = append(added, id)
		}
	}
	slices.SortFunc(added, extractor.CompareUTF16)
	return Composition{BuiltIn: before, Extraction: extended, Added: added}, nil
}

// preserved fails for the first built-in item the extension lost or changed: changed from kept, each item as the
// built-in drew it, to drew, each as the extension drew it, both as JSON text taken before the next run.
func preserved(before, after extractor.Extraction, kept, drew map[string]string, equivalent Equivalent) error {
	entities := map[string]extractor.Entity{}
	for _, entity := range after.Entities {
		entities[entity.ID] = entity
	}
	for _, entity := range before.Entities {
		found, ok := entities[entity.ID]
		if err := check(entity.ID, kept[entity.ID], drew[entity.ID], entity, found, ok, equivalent); err != nil {
			return err
		}
	}
	relationships := map[string]extractor.Relationship{}
	for _, relationship := range after.Relationships {
		relationships[relationship.ID] = relationship
	}
	for _, relationship := range before.Relationships {
		found, ok := relationships[relationship.ID]
		if err := check(relationship.ID, kept[relationship.ID], drew[relationship.ID], relationship, found, ok, equivalent); err != nil {
			return err
		}
	}
	return nil
}

// check fails unless the extension kept the built-in's item, as it was (was, its JSON text) or equivalent: now is the
// extension's item's JSON text.
func check(id, was, now string, before, after any, found bool, equivalent Equivalent) error {
	if !found {
		return errors.New(say(messageExtensionLostItem, "id", id))
	}
	if now == was {
		return nil
	}
	if equivalent != nil {
		before, err := detached(before)
		if err != nil {
			return err
		}
		after, err := detached(after)
		if err != nil {
			return err
		}
		if equivalent(before, after) {
			return nil
		}
	}
	return errors.New(say(messageExtensionChangedItem, "id", id))
}
