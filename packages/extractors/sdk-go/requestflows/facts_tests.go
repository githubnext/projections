package requestflows

// Tests: constant comparisons, with their subjects structurally.

import (
	"go/ast"
	"go/constant"
	"go/token"
	"go/types"
)

// expression is expr structurally (see Expression).
func (v *factVisitor) expression(expr ast.Expr) Expression {
	expr = unparen(expr)
	out := Expression{Text: types.ExprString(expr), Type: v.info.TypeOf(expr)}
	for {
		selector, ok := expr.(*ast.SelectorExpr)
		if !ok {
			break
		}
		selection := v.info.Selections[selector]
		if selection == nil {
			// A qualified identifier (`pkg.Current`): a package-level variable is the root.
			out.Root, _ = v.info.Uses[selector.Sel].(*types.Var)
			return out
		}
		field, ok := selection.Obj().(*types.Var)
		if selection.Kind() != types.FieldVal || !ok {
			return out
		}
		out.Path = append([]*types.Var{field}, out.Path...)
		expr = unparen(selector.X)
	}
	if index, ok := expr.(*ast.IndexExpr); ok && len(out.Path) == 0 {
		// `path[0]`: an element of a variable at a constant index.
		if at, ok := constantInt(v.info, index.Index); ok {
			out.Indexed, out.Index = true, at
			expr = unparen(index.X)
		}
	}
	if ident, ok := expr.(*ast.Ident); ok {
		out.Root, _ = v.info.Uses[ident].(*types.Var)
	}
	return out
}

// constantInt is the value of a constant integer expression.
func constantInt(info *types.Info, expr ast.Expr) (int, bool) {
	tv, ok := info.Types[expr]
	if !ok || tv.Value == nil || tv.Value.Kind() != constant.Int {
		return 0, false
	}
	value, exact := constant.Int64Val(tv.Value)
	return int(value), exact
}

// switchStmt records each case of a switch on a value, and each case of a tagless switch made of == tests.
func (v *factVisitor) switchStmt(node *ast.SwitchStmt) {
	if v.fn == nil {
		return
	}
	for _, stmt := range node.Body.List {
		clause, ok := stmt.(*ast.CaseClause)
		if !ok {
			continue
		}
		body := &ast.BlockStmt{List: clause.Body}
		if node.Tag != nil {
			var values []Value
			for _, expr := range clause.List {
				if value, ok := v.value(expr); ok {
					values = append(values, value)
				}
			}
			if len(values) > 0 {
				v.facts.Tests = append(v.facts.Tests, Test{Func: v.fn, Subject: v.expression(node.Tag), Values: values, Calls: v.calls(body),
					Switch: true, Position: v.position(clause)})
			}
			continue
		}
		for _, expr := range clause.List {
			for _, test := range v.comparisons(expr) {
				test.Calls, test.Switch, test.Position = v.calls(body), true, v.position(clause)
				v.facts.Tests = append(v.facts.Tests, test)
			}
		}
	}
}

// equalTests records the == tests of cond, an if statement's condition (guarding body) or a returned expression.
func (v *factVisitor) equalTests(cond ast.Expr, body ast.Node, at ast.Node) {
	if v.fn == nil || cond == nil {
		return
	}
	for _, test := range v.comparisons(cond) {
		test.Calls, test.Position = v.calls(body), v.position(at)
		v.facts.Tests = append(v.facts.Tests, test)
	}
}

// comparisons are the `x == constant` terms of an || chain, one Test per subject, in source order.
func (v *factVisitor) comparisons(expr ast.Expr) []Test {
	var out []Test
	index := map[string]int{}
	var collect func(expr ast.Expr)
	collect = func(expr ast.Expr) {
		binary, ok := unparen(expr).(*ast.BinaryExpr)
		if !ok {
			return
		}
		switch binary.Op {
		case token.LOR:
			collect(binary.X)
			collect(binary.Y)
		case token.EQL:
			subject, constantSide := binary.X, binary.Y
			value, ok := v.value(constantSide)
			if !ok || value.Func != nil {
				subject, constantSide = binary.Y, binary.X
				value, ok = v.value(constantSide)
			}
			if !ok || value.Func != nil {
				return
			}
			if _, isConstant := v.value(subject); isConstant {
				return
			}
			expression := v.expression(subject)
			at, seen := index[expression.Text]
			if !seen {
				at = len(out)
				index[expression.Text] = at
				out = append(out, Test{Func: v.fn, Subject: expression})
			}
			out[at].Values = append(out[at].Values, value)
		}
	}
	collect(expr)
	return out
}

// guards records the module predicates cond calls, alone or as terms an `&&` joins, as guards of body.
func (v *factVisitor) guards(cond ast.Expr, body ast.Node, at ast.Node) {
	if v.fn == nil {
		return
	}
	var terms []ast.Expr
	var collect func(expr ast.Expr)
	collect = func(expr ast.Expr) {
		if binary, ok := unparen(expr).(*ast.BinaryExpr); ok && binary.Op == token.LAND {
			collect(binary.X)
			collect(binary.Y)
			return
		}
		terms = append(terms, unparen(expr))
	}
	collect(cond)
	for _, term := range terms {
		negated := false
		if not, ok := term.(*ast.UnaryExpr); ok && not.Op == token.NOT {
			term, negated = unparen(not.X), true
		}
		call, ok := term.(*ast.CallExpr)
		if !ok || len(call.Args) == 0 {
			continue
		}
		predicate := staticCallee(v.info, call)
		if predicate == nil || predicate.Pkg() == nil || !v.program.Matched[predicate.Pkg().Path()] {
			continue
		}
		v.facts.Guards = append(v.facts.Guards, Guard{Func: v.fn, Predicate: predicate, Argument: v.expression(call.Args[0]),
			Negated: negated, Calls: v.calls(body), Position: v.position(at)})
	}
}
