package requestflows

// Walking a function body for its branches and calls, in order, so each knows the branches it is inside and the
// returning branches before it.

import (
	"go/ast"
	"go/token"
	"go/types"
	"slices"
)

// place is where a statement is: the innermost branch it is in (-1 for none), and the earlier branches that return
// (see Branch.Unless).
type place struct {
	parent int
	unless []int
}

// branchWalk records the branches and calls below node.
func (v *factVisitor) branchWalk(node ast.Node, in place) {
	ast.Inspect(node, func(node ast.Node) bool {
		switch node := node.(type) {
		case *ast.BlockStmt:
			v.block(node.List, in)
			return false
		case *ast.IfStmt:
			v.ifStmt(node, in)
			return false
		case *ast.SwitchStmt:
			v.switchCases(node, in)
			return false
		case *ast.CallExpr:
			v.call(node, in)
		}
		return true
	})
}

// block walks a block's statements in order: after an if statement without an else whose body returns, the rest of
// the block runs only when its branch wasn't taken.
func (v *factVisitor) block(list []ast.Stmt, in place) {
	in.unless = slices.Clip(in.unless)
	for _, stmt := range list {
		node, ok := stmt.(*ast.IfStmt)
		if !ok {
			v.branchWalk(stmt, in)
			continue
		}
		at := v.ifStmt(node, in)
		if node.Else == nil && v.returns(node.Body) {
			in.unless = append(in.unless, at)
		}
	}
}

// ifStmt records an if statement's branch and walks it, returning the branch's index.
func (v *factVisitor) ifStmt(node *ast.IfStmt, in place) int {
	if node.Init != nil {
		v.branchWalk(node.Init, in)
	}
	v.branchWalk(node.Cond, in)
	at := v.branch(in, v.conditions(node.Cond), false, node.Body, node)
	v.block(node.Body.List, place{parent: at, unless: in.unless})
	if node.Else != nil {
		v.branchWalk(node.Else, in)
	}
	return at
}

// switchCases records each case of a switch as a branch, naming its siblings, and walks them.
func (v *factVisitor) switchCases(node *ast.SwitchStmt, in place) {
	if node.Init != nil {
		v.branchWalk(node.Init, in)
	}
	if node.Tag != nil {
		v.branchWalk(node.Tag, in)
	}
	var cases []int
	var fellFrom []Condition
	for _, stmt := range node.Body.List {
		clause, ok := stmt.(*ast.CaseClause)
		if !ok {
			continue
		}
		for _, expr := range clause.List {
			v.branchWalk(expr, in)
		}
		conditions := v.caseConditions(node.Tag, clause.List)
		if fellFrom != nil {
			conditions = either(fellFrom, conditions)
		}
		at := v.branch(in, conditions, clause.List == nil, &ast.BlockStmt{List: clause.Body}, clause)
		cases = append(cases, at)
		v.block(clause.Body, place{parent: at, unless: in.unless})
		fellFrom = nil
		if fallsThrough(clause.Body) {
			fellFrom = conditions
		}
	}
	for _, at := range cases {
		v.facts.Branches[at].Siblings = slices.DeleteFunc(slices.Clone(cases), func(other int) bool { return other == at })
	}
}

// fallsThrough is whether a case's body ends with fallthrough.
func fallsThrough(body []ast.Stmt) bool {
	if len(body) == 0 {
		return false
	}
	branch, ok := body[len(body)-1].(*ast.BranchStmt)
	return ok && branch.Tok == token.FALLTHROUGH
}

// either are the conditions of a case a previous one falls through into: it runs when either case's hold. Each side
// that is one comparison term joins the other's by ||; otherwise the case runs under one opaque term. A default case
// (no conditions) a case falls into keeps none: it runs regardless.
func either(previous, own []Condition) []Condition {
	if len(previous) == 0 || len(own) == 0 {
		return nil
	}
	if len(previous) == 1 && len(own) == 1 && !previous[0].Opaque && !own[0].Opaque {
		return []Condition{{Any: append(slices.Clone(previous[0].Any), own[0].Any...), Text: previous[0].Text + " || " + own[0].Text}}
	}
	return []Condition{{Opaque: true, Text: "fallthrough"}}
}

// returns is whether a block ends by returning or panicking.
func (v *factVisitor) returns(body *ast.BlockStmt) bool {
	if len(body.List) == 0 {
		return false
	}
	switch last := body.List[len(body.List)-1].(type) {
	case *ast.ReturnStmt:
		return true
	case *ast.ExprStmt:
		call, ok := last.X.(*ast.CallExpr)
		if !ok {
			return false
		}
		builtin, ok := v.info.Uses[calledIdentOf(call)].(*types.Builtin)
		return ok && builtin.Name() == "panic"
	}
	return false
}

// branch records a branch and returns its index.
func (v *factVisitor) branch(in place, conditions []Condition, isDefault bool, body ast.Node, at ast.Node) int {
	v.facts.Branches = append(v.facts.Branches, Branch{Func: v.fn, Parent: in.parent, Unless: in.unless, Conditions: conditions,
		Default: isDefault, Calls: v.calls(body), Position: v.position(at)})
	return len(v.facts.Branches) - 1
}
