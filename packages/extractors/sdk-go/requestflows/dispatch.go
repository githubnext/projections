package requestflows

// Conventions most teams have, each a stage in a line: entry points dispatched by a constant (tools, events, commands)
// and loops started in the background.

import (
	"go/types"
	"sort"
)

// A Subject picks the tests a dispatcher reads (see Dispatch).
type Subject interface {
	// matcher is the subject's rule for the analyzed module, or an error saying what the module lacks.
	matcher(*Analysis) (func(Test) bool, error)
}

type fieldSubject struct{ typeName, field string }

func (s fieldSubject) matcher(a *Analysis) (func(Test) bool, error) {
	field, err := a.Field(s.typeName, s.field)
	if err != nil {
		return nil, err
	}
	// A generic struct's instantiations have fields of their own; Origin is the declared one.
	return func(test Test) bool {
		selected := test.Subject.Field()
		return selected != nil && selected.Origin() == field.Origin()
	}, nil
}

// ByField picks the tests of a struct field, wherever its value is tested: typeName as Analysis.Type names it
// (`internal/rpc.Request`), and field its name (`Method`).
func ByField(typeName, field string) Subject { return fieldSubject{typeName, field} }

type matching func(Test) bool

func (m matching) matcher(*Analysis) (func(Test) bool, error) { return m, nil }

// Matching picks the tests a rule of the convention's own picks.
func Matching(rule func(Test) bool) Subject { return matching(rule) }

// Dispatch adds an entry point in ns for each constant the tests subject picks compare against, keyed and labeled by
// the constant's value: a tool, an event, a command. Each runs what the cases testing it call. An empty constant names
// none. Put it before StageReach, which draws the entry points. Its name is `<ns>/dispatch`.
func Dispatch(ns Namespace, subject Subject) Stage {
	return Stage{Name: string(ns) + "/dispatch", Run: func(cx *Context) error {
		match, err := subject.matcher(cx.Analysis)
		if err != nil {
			return err
		}
		for _, test := range cx.Facts().Tests {
			if !match(test) {
				continue
			}
			for _, value := range test.Values {
				// An empty constant (`case "":`) names no entry point.
				if value.Text == "" {
					continue
				}
				entry, err := cx.AddEntry(ns, value.Text, value.Text, nil)
				if err != nil {
					return err
				}
				for _, fn := range test.Calls {
					entry.Runs(fn)
				}
			}
		}
		return nil
	}}
}

// Background adds an entry point in ns for each goroutine the module starts (see Goroutine), keyed `go <function>`
// by the function it runs, named relative to the module (FunctionName), or by the function that starts it for a
// literal that does more, and labeled with its short name. Each runs what the goroutine runs. Put it before StageReach,
// which draws the entry points. Its name is `<ns>/background`.
func Background(ns Namespace) Stage {
	return Stage{Name: string(ns) + "/background", Run: func(cx *Context) error {
		for _, goroutine := range cx.Facts().Goroutines {
			named := goroutine.Target
			if named == nil {
				named = goroutine.Func
			}
			// Keyed by the function's name in the module, unique; labeled by its short name.
			entry, err := cx.AddEntry(ns, "go "+FunctionName(named, cx.Module()), "go "+displayName(named), nil)
			if err != nil {
				return err
			}
			if goroutine.lit != nil {
				entry.Steps = append(entry.Steps, Step{Role: RoleHandler, lit: goroutine.lit})
				continue
			}
			for _, fn := range sortedFuncs(goroutine.Calls) {
				entry.Runs(fn)
			}
		}
		return nil
	}}
}

// sortedFuncs are fns by full name.
func sortedFuncs(fns []*types.Func) []*types.Func {
	out := append([]*types.Func(nil), fns...)
	sort.Slice(out, func(i, j int) bool { return out[i].FullName() < out[j].FullName() })
	return out
}
