package extractor

import (
	"errors"
	"slices"
)

// Fluency is the Fluency and Unrecorded an extraction of schema (empty: DefaultSchema), following vocabularies, states
// when its stages recorded the facts at recorded (the pipeline's Recorded, the facts of the stages that ran), from the
// fact table every SDK shares (docs/contracts/fluency.md): the current level of the schema and each vocabulary with
// facts, and every fact of them not recorded, sorted key by key in UTF-16 order. Each is nil when it has none, so
// both are when none has facts. Set them on the extraction:
//
//	e.Fluency, e.Unrecorded, err = extractor.Fluency(e.Schema, e.Vocabularies, state.Recorded())
//
// It fails when a recorded path names no fact of them, which a typo would.
func Fluency(schema string, vocabularies []string, recorded [][]string) (levels map[string]int, unrecorded [][]string, err error) {
	if schema == "" {
		schema = DefaultSchema
	}
	owners := append([]string{schema}, vocabularies...)
	var known []fact
	for _, each := range facts {
		if slices.Contains(owners, each.owner) {
			known = append(known, each)
		}
	}
	isKnown := func(path []string) bool {
		return slices.ContainsFunc(known, func(each fact) bool { return slices.Equal(each.path, path) })
	}
	for _, path := range recorded {
		if !isKnown(path) {
			return nil, nil, errors.New(say(messageFactUnknown, "fact", quoted(path), "schema", schema))
		}
	}
	if len(known) == 0 {
		return nil, nil, nil
	}
	levels = map[string]int{}
	for _, each := range known {
		levels[each.owner] = max(levels[each.owner], each.since)
	}
	for _, each := range known {
		if !slices.ContainsFunc(recorded, func(path []string) bool { return slices.Equal(path, each.path) }) {
			unrecorded = append(unrecorded, slices.Clone(each.path))
		}
	}
	slices.SortFunc(unrecorded, comparePaths)
	return levels, slices.CompactFunc(unrecorded, slices.Equal[[]string]), nil
}

// comparePaths orders fact paths key by key, in UTF-16 order, a path before the longer ones it begins.
func comparePaths(a, b []string) int {
	for i := range min(len(a), len(b)) {
		if order := CompareUTF16(a[i], b[i]); order != 0 {
			return order
		}
	}
	return len(a) - len(b)
}
