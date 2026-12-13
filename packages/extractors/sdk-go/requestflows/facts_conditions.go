package requestflows

// Reading a branch's conditions: comparisons with constants joined by && and ||, either way round.

import (
	"go/ast"
	"go/token"
	"go/types"
	"strings"
)

// conditions are the terms of cond joined by &&.
func (v *factVisitor) conditions(cond ast.Expr) []Condition {
	var out []Condition
	var collect func(expr ast.Expr)
	collect = func(expr ast.Expr) {
		if binary, ok := unparen(expr).(*ast.BinaryExpr); ok && binary.Op == token.LAND {
			collect(binary.X)
			collect(binary.Y)
			return
		}
		out = append(out, v.condition(expr))
	}
	collect(cond)
	return out
}

// caseConditions are a case's conditions: on a value, one comparing it with each constant; tagless, the terms of its
// one expression, or of several (`case a, b:`) one term joining them.
func (v *factVisitor) caseConditions(tag ast.Expr, list []ast.Expr) []Condition {
	if len(list) == 0 {
		return nil
	}
	if tag == nil && len(list) == 1 {
		return v.conditions(list[0])
	}
	condition := Condition{}
	var texts []string
	for _, expr := range list {
		texts = append(texts, types.ExprString(expr))
		if tag == nil {
			term := v.condition(expr)
			condition.Opaque = condition.Opaque || term.Opaque
			condition.Any = append(condition.Any, term.Any...)
			condition.Calls = append(condition.Calls, term.Calls...)
			continue
		}
		value, ok := v.value(expr)
		if !ok {
			condition.Opaque = true
			condition.Calls = append(condition.Calls, v.calls(expr)...)
			continue
		}
		condition.Any = append(condition.Any, Comparison{Subject: v.expression(tag), Op: token.EQL, Value: value})
	}
	condition.Text = strings.Join(texts, ", ")
	if condition.Opaque {
		condition.Any = nil
	}
	return []Condition{condition}
}

// condition is one term: comparisons with constants joined by ||, else opaque.
func (v *factVisitor) condition(expr ast.Expr) Condition {
	out := Condition{Text: types.ExprString(unparen(expr))}
	var collect func(expr ast.Expr) bool
	collect = func(expr ast.Expr) bool {
		binary, ok := unparen(expr).(*ast.BinaryExpr)
		if !ok {
			return false
		}
		if binary.Op == token.LOR {
			return collect(binary.X) && collect(binary.Y)
		}
		comparison, ok := v.comparison(binary)
		if ok {
			out.Any = append(out.Any, comparison)
		}
		return ok
	}
	if !collect(expr) {
		return Condition{Opaque: true, Calls: v.calls(expr), Text: out.Text}
	}
	return out
}

// mirrored is a comparison's operator with its sides swapped: `3 < len(x)` is `len(x) > 3`.
var mirrored = map[token.Token]token.Token{
	token.EQL: token.EQL, token.NEQ: token.NEQ, token.LSS: token.GTR, token.GTR: token.LSS, token.LEQ: token.GEQ, token.GEQ: token.LEQ,
}

// comparison reads a comparison of an expression, or its length, with a constant, either way round.
func (v *factVisitor) comparison(binary *ast.BinaryExpr) (Comparison, bool) {
	swapped, ok := mirrored[binary.Op]
	if !ok {
		return Comparison{}, false
	}
	subject, constantSide, op := binary.X, binary.Y, binary.Op
	if _, isConstant := v.value(subject); isConstant {
		subject, constantSide, op = binary.Y, binary.X, swapped
	}
	value, ok := v.value(constantSide)
	if !ok || value.Func != nil {
		return Comparison{}, false
	}
	if _, isConstant := v.value(subject); isConstant {
		return Comparison{}, false
	}
	comparison := Comparison{Op: op, Value: value}
	if call, ok := unparen(subject).(*ast.CallExpr); ok && len(call.Args) == 1 {
		if builtin, ok := v.info.Uses[calledIdentOf(call)].(*types.Builtin); ok && builtin.Name() == "len" {
			comparison.Length, subject = true, call.Args[0]
		}
	}
	comparison.Subject = v.expression(subject)
	return comparison, true
}

// calledIdentOf is the identifier a call calls by name, or nil.
func calledIdentOf(call *ast.CallExpr) *ast.Ident {
	ident, _ := unparen(call.Fun).(*ast.Ident)
	return ident
}
