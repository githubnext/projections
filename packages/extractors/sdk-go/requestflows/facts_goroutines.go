package requestflows

// Goroutines: the functions and literals the module starts concurrently.

import (
	"go/ast"
	"go/types"
)

// goroutine records a goroutine running fun: a function literal, or a function value (called by call, for a `go`
// statement).
func (v *factVisitor) goroutine(fun ast.Expr, call *ast.CallExpr, at ast.Node) {
	if v.fn == nil {
		return
	}
	goroutine := Goroutine{Func: v.fn, Position: v.position(at)}
	if lit, ok := unparen(fun).(*ast.FuncLit); ok {
		goroutine.Calls = v.calls(lit.Body)
		if len(lit.Body.List) == 1 && len(goroutine.Calls) == 1 {
			goroutine.Target = goroutine.Calls[0]
		} else if v.summarize != nil {
			// A literal that does more runs as itself: its calls and the clients it uses directly.
			goroutine.lit = v.summarize(lit)
		}
	} else {
		var target *types.Func
		if call != nil {
			target = staticCallee(v.info, call)
		} else if value, ok := v.value(fun); ok {
			target = value.Func
		}
		if target != nil && target.Pkg() != nil && v.program.Matched[target.Pkg().Path()] {
			goroutine.Target, goroutine.Calls = target.Origin(), []*types.Func{target.Origin()}
		}
	}
	if goroutine.Target != nil || len(goroutine.Calls) > 0 || goroutine.lit != nil {
		v.facts.Goroutines = append(v.facts.Goroutines, goroutine)
	}
}
