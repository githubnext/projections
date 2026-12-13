package requestflows

// Convention facts: what a module's code says about its own conventions in constants, tables and fields, gathered while
// each package's syntax is loaded, so an extension never parses the module again. A team whose convention is "a tool is
// read-only when its constant is in this predicate's case list" reads Tests; "a handler is registered by putting it in
// this map" reads Members; "a service is wired by assigning this field" reads Fields.

import (
	"go/token"
	"go/types"
)

// Value is a constant or a function an expression names: Text is a constant's value (a string's contents, unquoted),
// Constant the named constant it came from (nil for a literal), Func the function or method value it names.
type Value struct {
	Text     string
	Constant *types.Const
	Func     *types.Func
}

// Expression is an expression a fact is about, structurally: the variable it starts from and the fields selected
// from it (`req.Method` is the parameter `req` and its field Method), so a convention matches what it means
// rather than how it is spelled. Path is the trailing field selections of any expression (`reqs[i].Method` selects
// Method); Root is the variable a chain of selections starts from, when it starts from one (a local, a parameter or
// a package-level variable), else nil. Text is how it is written, for display only.
type Expression struct {
	Root *types.Var
	Path []*types.Var
	// Indexed is whether the expression is an element of its root at a constant Index (`path[0]`).
	Indexed bool
	Index   int
	Type    types.Type
	Text    string
}

// Field is the last field the expression selects, or nil for an expression that doesn't end in a field selection.
func (e Expression) Field() *types.Var {
	if len(e.Path) == 0 || e.Indexed {
		return nil
	}
	return e.Path[len(e.Path)-1]
}

// Test is one comparison of an expression against constants: a `case` of a switch on it (`switch name { case a, b: }`,
// or `switch { case x == a || x == b: }`), or `==` tests joined by `||` (`return x == a || x == b`, `if x == a {}`).
type Test struct {
	// Func is the declared function the test is in.
	Func *types.Func
	// Subject is the tested expression (`name`, `req.Method`), and Values the constants it is tested against, in
	// source order.
	Subject Expression
	Values  []Value
	// Calls are the module functions the guarded code calls: the case's body, or the if statement's; none for a test
	// that only yields a boolean.
	Calls []*types.Func
	// Switch is whether it is a switch case rather than `==` tests.
	Switch   bool
	Position token.Position
}

// Member is one entry of a map, slice or array literal whose key (or element) is a constant: the table a convention
// lists names in.
type Member struct {
	// Func is the declared function the literal is in, or nil for a package-level one.
	Func *types.Func
	// Table is what holds the literal: the variable or field it initializes or is assigned to, or nil.
	Table types.Object
	// Key is the entry's constant key (a slice's or array's element), and Value its value when that is a constant or
	// names a function.
	Key      Value
	Value    *Value
	Position token.Position
}

// Assignment is one struct field given a constant or a function: `x.Field = v`, or `T{Field: v}`.
type Assignment struct {
	// Func is the declared function the assignment is in, or nil for a package-level one.
	Func     *types.Func
	Field    *types.Var
	Value    Value
	Position token.Position
}

// Guard is a branch that runs when a module predicate holds: `if isMutation(req.Method) { … }`, also as one
// of the terms an `&&` joins. A convention whose predicates list names (a method's capability) reads which names reach
// the guarded calls.
type Guard struct {
	// Func is the declared function the branch is in, and Predicate the module function its condition calls.
	Func      *types.Func
	Predicate *types.Func
	// Argument is the predicate's first argument, structurally; Negated, whether the condition is `!predicate(…)`.
	Argument Expression
	Negated  bool
	// Calls are the module functions the guarded branch calls, in source order.
	Calls    []*types.Func
	Position token.Position
}

// Goroutine is a function the module starts concurrently: with a `go` statement (`go s.loop(ctx)`, or a literal
// `go func() { … }()`), or with a library function that runs its argument concurrently (errgroup's Go and TryGo,
// sync.WaitGroup's Go).
type Goroutine struct {
	// Func is the declared function that starts it.
	Func *types.Func
	// Target is the module function it runs, or that its literal only calls; nil for a literal that does more.
	Target *types.Func
	// Calls are the module functions a literal calls, in source order (Target alone for a function value).
	Calls    []*types.Func
	Position token.Position
	// lit is the literal's summary when it does more than call Target: Background runs it.
	lit *fnFacts
}

// spawners are the library functions that run their function argument concurrently, by full name.
var spawners = map[string]bool{
	"(*golang.org/x/sync/errgroup.Group).Go":    true,
	"(*golang.org/x/sync/errgroup.Group).TryGo": true,
	"(*sync.WaitGroup).Go":                      true,
}

// Record is one element of a table that is a struct literal: a row such as `{Method: "GET", Path: "/items", Target:
// "/internal/items"}`, with the fields given a constant or function, in source order.
type Record struct {
	// Func is the declared function the table is in (nil for a package-level table), and Table the variable or field
	// holding it, when it is held by one. Type is the row's struct type, whether the table holds it or a pointer to it.
	Func     *types.Func
	Table    types.Object
	Type     types.Type
	Fields   []RecordField
	Position token.Position
}

// RecordField is one field of a Record and its value.
type RecordField struct {
	Field *types.Var
	Value Value
}

// Value is the value the record gives field.
func (r Record) Value(field *types.Var) (Value, bool) {
	for _, given := range r.Fields {
		if given.Field == field {
			return given.Value, true
		}
	}
	return Value{}, false
}

// Facts are a module's convention facts, in the order its packages were loaded and, within a package, source order.
type Facts struct {
	Tests       []Test
	Members     []Member
	Assignments []Assignment
	Goroutines  []Goroutine
	Guards      []Guard
	Branches    []Branch
	Calls       []Call
	Records     []Record
}

// TestsIn are the tests in fn.
func (f *Facts) TestsIn(fn *types.Func) []Test {
	var out []Test
	for _, test := range f.Tests {
		if test.Func == fn {
			out = append(out, test)
		}
	}
	return out
}
