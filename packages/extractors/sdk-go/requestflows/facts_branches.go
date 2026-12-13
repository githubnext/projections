package requestflows

// Branches and calls: the conditions each branch of a function runs under, and what each call hands on, so a
// convention can follow a value through the branches that test it and the functions it is passed to. Hand-written path
// dispatch is the common case: a handler splits the URL path, each branch that tests its segments is a route, and a
// branch that passes the rest of the path (`h.orders(w, r, path[2:])`) hands its matched prefix to another dispatcher.

import (
	"go/token"
	"go/types"
)

// Comparison is one comparison with a constant: `path[0] == "stores"`, `len(path) >= 3`, `r.Method == "GET"`.
type Comparison struct {
	Subject Expression
	// Length is whether the comparison is of Subject's length (`len(path) == 3`).
	Length bool
	// Op is the comparison, written with Subject on the left: `3 < len(path)` is `len(path) > 3`.
	Op    token.Token
	Value Value
}

// Condition is one term of a branch's condition, the terms joined by &&: comparisons joined by || (one for a plain
// comparison). A term that isn't comparisons with constants (a call, a flag) is Opaque, with its Text and the module
// functions it calls (`ready(r)` calls ready), so a convention can match a predicate structurally.
type Condition struct {
	Any    []Comparison
	Opaque bool
	Calls  []*types.Func
	Text   string
}

// Branch is an if statement's body, or a switch's case, with the conditions it runs under.
type Branch struct {
	// Func is the declared function the branch is in.
	Func *types.Func
	// Parent is the index in Facts.Branches of the branch this one is inside, or -1 for one at the function's top.
	Parent int
	// Conditions are the branch's own: the terms of an if's condition, of a tagless case's expression, or for a case
	// of a switch on a value, one Condition comparing the value with each of the case's constants. A switch's default
	// case has none, and Default set.
	Conditions []Condition
	Default    bool
	// Unless are the indexes in Facts.Branches of the earlier branches, in its blocks, that return: it runs only when
	// none of them was taken (`if r.Method == http.MethodGet { …; return }` before it).
	Unless []int
	// Siblings are the indexes in Facts.Branches of the other cases of a switch's case, in source order: a default
	// case runs when none of theirs hold.
	Siblings []int
	// Calls are the module functions the branch calls, nested branches included, in source order.
	Calls    []*types.Func
	Position token.Position
}

// Call is one call of a module function: where it is and what it passes. A convention follows a value into the
// function it is handed to (`h.orders(w, r, path[2:])` passes path from 2 as orders' parameter path), or leaves out the
// calls a branch makes for a case its entry point never is.
type Call struct {
	// Func is the declared function the call is in (a function literal's calls are its declaring function's), and
	// Branch the index in Facts.Branches of the innermost branch the call is in, or -1.
	Func   *types.Func
	Branch int
	// Unless are the earlier branches that return, as Branch.Unless: the call runs only when none of them was taken.
	Unless []int
	// Callee is the module function called (a generic function's declaration), or the module interface method.
	Callee *types.Func
	// Arguments are the arguments that are a variable, or a slice of one from a constant index.
	Arguments []Argument
	Position  token.Position
}

// Argument is an argument of a Call that is a variable, or a slice of one from a constant index.
type Argument struct {
	// Param is the callee's parameter the argument is.
	Param *types.Var
	// Value is the variable passed; Slice is whether it is sliced, from Low (`path[2:]`).
	Value Expression
	Slice bool
	Low   int
}

// CallsIn are the calls in fn, in source order.
func (f *Facts) CallsIn(fn *types.Func) []Call {
	var out []Call
	for _, call := range f.Calls {
		if call.Func == fn {
			out = append(out, call)
		}
	}
	return out
}

// BranchesIn are the indexes in Facts.Branches of the branches in fn, in source order.
func (f *Facts) BranchesIn(fn *types.Func) []int {
	var out []int
	for i, branch := range f.Branches {
		if branch.Func == fn {
			out = append(out, i)
		}
	}
	return out
}

// Chain is the branch at index and the branches it is inside, outermost first: every condition it runs under.
func (f *Facts) Chain(index int) []Branch {
	var out []Branch
	for at := index; at >= 0 && at < len(f.Branches); at = f.Branches[at].Parent {
		out = append([]Branch{f.Branches[at]}, out...)
	}
	return out
}
