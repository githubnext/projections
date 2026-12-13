package requestflows

// Gathering the convention facts while each package loads: values, calls and the walk.

import (
	"go/ast"
	"go/constant"
	"go/token"
	"go/types"

	"github.com/githubnext/projections/packages/extractors/sdk-go/goprogram"
)

// factVisitor gathers one package's facts.
type factVisitor struct {
	facts   *Facts
	program *goprogram.Program
	info    *types.Info
	fn      *types.Func
	// recorded are the literals recorded already (see composite).
	recorded map[*ast.CompositeLit]bool
	// summarize summarizes a function literal as the core summarizes functions: what it calls and the sinks it uses.
	summarize func(*ast.FuncLit) *fnFacts
}

func (f *Facts) visit(program *goprogram.Program, pkg *types.Package, files []*ast.File, info *types.Info, summarize func(*ast.FuncLit) *fnFacts) {
	if testSupport(pkg) {
		return
	}
	v := &factVisitor{facts: f, program: program, info: info, summarize: summarize}
	for _, file := range files {
		for _, decl := range file.Decls {
			switch decl := decl.(type) {
			case *ast.FuncDecl:
				fn, _ := info.Defs[decl.Name].(*types.Func)
				if decl.Body == nil || fn == nil {
					continue
				}
				v.fn = fn
				v.walk(decl.Body)
				v.branchWalk(decl.Body, place{parent: -1})
			case *ast.GenDecl:
				v.fn = nil
				v.walk(decl)
			}
		}
	}
}

func (v *factVisitor) position(node ast.Node) token.Position {
	return v.program.Fset.Position(node.Pos())
}

// walk records the facts below node.
func (v *factVisitor) walk(node ast.Node) {
	ast.Inspect(node, func(node ast.Node) bool {
		switch node := node.(type) {
		case *ast.SwitchStmt:
			v.switchStmt(node)
		case *ast.IfStmt:
			v.equalTests(node.Cond, node.Body, node)
			v.guards(node.Cond, node.Body, node)
		case *ast.ReturnStmt:
			for _, result := range node.Results {
				v.equalTests(result, nil, result)
			}
		case *ast.AssignStmt:
			v.assign(node)
		case *ast.ValueSpec:
			v.valueSpec(node)
		case *ast.CompositeLit:
			v.composite(node, nil)
		case *ast.GoStmt:
			v.goroutine(node.Call.Fun, node.Call, node)
		case *ast.CallExpr:
			if fn := staticCallee(v.info, node); fn != nil && spawners[fn.FullName()] && len(node.Args) == 1 {
				v.goroutine(node.Args[0], nil, node)
			}
		}
		return true
	})
}

// value is the constant or function expr names, if it names one.
func (v *factVisitor) value(expr ast.Expr) (Value, bool) {
	expr = unparen(expr)
	if tv, ok := v.info.Types[expr]; ok && tv.Value != nil {
		out := Value{Text: constantText(tv.Value)}
		switch expr := expr.(type) {
		case *ast.Ident:
			out.Constant, _ = v.info.Uses[expr].(*types.Const)
		case *ast.SelectorExpr:
			out.Constant, _ = v.info.Uses[expr.Sel].(*types.Const)
		}
		return out, true
	}
	var ident *ast.Ident
	switch expr := expr.(type) {
	case *ast.Ident:
		ident = expr
	case *ast.SelectorExpr:
		ident = expr.Sel
	}
	if ident != nil {
		if fn, ok := v.info.Uses[ident].(*types.Func); ok {
			return Value{Text: fn.FullName(), Func: fn}, true
		}
	}
	return Value{}, false
}

// constantText is a constant's value as Go would print it, with a string's quotes removed.
func constantText(value constant.Value) string {
	if value.Kind() == constant.String {
		return constant.StringVal(value)
	}
	return value.ExactString()
}

// calls are the module functions body calls statically, in source order, once each.
func (v *factVisitor) calls(body ast.Node) []*types.Func {
	if body == nil {
		return nil
	}
	var out []*types.Func
	seen := map[*types.Func]bool{}
	ast.Inspect(body, func(node ast.Node) bool {
		if call, ok := node.(*ast.CallExpr); ok {
			// A generic function's instantiations are its declaration, as the core keys them.
			if fn := staticCallee(v.info, call); fn != nil && fn.Pkg() != nil && v.program.Matched[fn.Pkg().Path()] && !seen[fn.Origin()] {
				seen[fn.Origin()] = true
				out = append(out, fn.Origin())
			}
		}
		return true
	})
	return out
}
