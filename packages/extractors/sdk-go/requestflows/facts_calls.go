package requestflows

// Recording each call of a module function and the arguments that are a variable or a slice of one.

import (
	"go/ast"
	"go/types"
)

// call records a call of a module function, with its arguments that are a variable or a slice of one.
func (v *factVisitor) call(call *ast.CallExpr, in place) {
	if v.fn == nil {
		return
	}
	callee := staticCallee(v.info, call)
	if callee == nil || callee.Pkg() == nil || !v.program.Matched[callee.Pkg().Path()] {
		return
	}
	callee = callee.Origin()
	signature, ok := callee.Type().(*types.Signature)
	if !ok {
		return
	}
	out := Call{Func: v.fn, Branch: in.parent, Unless: in.unless, Callee: callee, Position: v.position(call)}
	for i, arg := range call.Args {
		if i >= signature.Params().Len() {
			break
		}
		if argument, ok := v.argument(arg, signature.Params().At(i)); ok {
			out.Arguments = append(out.Arguments, argument)
		}
	}
	v.facts.Calls = append(v.facts.Calls, out)
}

// argument reads an argument that is a variable, or a slice of one from a constant index.
func (v *factVisitor) argument(arg ast.Expr, param *types.Var) (Argument, bool) {
	out := Argument{Param: param}
	if slice, ok := unparen(arg).(*ast.SliceExpr); ok && slice.High == nil && !slice.Slice3 {
		if slice.Low != nil {
			low, exact := constantInt(v.info, slice.Low)
			if !exact {
				return Argument{}, false
			}
			out.Low = low
		}
		out.Slice, arg = true, slice.X
	}
	if _, ok := unparen(arg).(*ast.Ident); !ok {
		return Argument{}, false
	}
	out.Value = v.expression(arg)
	return out, out.Value.Root != nil
}
