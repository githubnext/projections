package requestflows

// Tables, field assignments and goroutines.

import (
	"go/ast"
	"go/types"
)

// assign records `x.Field = value` and the tables literals assigned to a variable or field hold.
func (v *factVisitor) assign(node *ast.AssignStmt) {
	if len(node.Lhs) != len(node.Rhs) {
		return
	}
	for i, lhs := range node.Lhs {
		target := v.object(lhs)
		if lit, ok := unparen(node.Rhs[i]).(*ast.CompositeLit); ok {
			v.composite(lit, target)
		}
		field, ok := target.(*types.Var)
		if !ok || !field.IsField() {
			continue
		}
		if value, ok := v.value(node.Rhs[i]); ok {
			v.facts.Assignments = append(v.facts.Assignments, Assignment{Func: v.fn, Field: field, Value: value, Position: v.position(node)})
		}
	}
}

// valueSpec records the tables a variable's literal initializer holds.
func (v *factVisitor) valueSpec(node *ast.ValueSpec) {
	for i, value := range node.Values {
		if i >= len(node.Names) {
			break
		}
		if lit, ok := unparen(value).(*ast.CompositeLit); ok {
			v.composite(lit, v.info.Defs[node.Names[i]])
		}
	}
}

// object is the variable or field expr names, or nil.
func (v *factVisitor) object(expr ast.Expr) types.Object {
	switch expr := unparen(expr).(type) {
	case *ast.Ident:
		if obj := v.info.Defs[expr]; obj != nil {
			return obj
		}
		return v.info.Uses[expr]
	case *ast.SelectorExpr:
		if selection := v.info.Selections[expr]; selection != nil {
			return selection.Obj()
		}
		return v.info.Uses[expr.Sel]
	}
	return nil
}

// composite records a literal's members (a map's constant keys, a slice's or array's constant elements) and its
// struct fields given a constant or function. Each literal is recorded once, with the table it was first seen held by:
// walk meets an assigned literal both from its assignment (with the table) and on its own (without), in that order.
func (v *factVisitor) composite(lit *ast.CompositeLit, table types.Object) {
	tv, ok := v.info.Types[lit]
	if !ok || v.seen(lit) {
		return
	}
	switch t := tv.Type.Underlying().(type) {
	case *types.Map:
		for _, element := range lit.Elts {
			kv, ok := element.(*ast.KeyValueExpr)
			if !ok {
				continue
			}
			key, ok := v.value(kv.Key)
			if !ok {
				continue
			}
			member := Member{Func: v.fn, Table: table, Key: key, Position: v.position(kv)}
			if value, ok := v.value(kv.Value); ok {
				member.Value = &value
			}
			v.facts.Members = append(v.facts.Members, member)
		}
	case *types.Slice, *types.Array:
		for _, element := range lit.Elts {
			if kv, ok := element.(*ast.KeyValueExpr); ok {
				element = kv.Value
			}
			if value, ok := v.value(element); ok && value.Func == nil {
				v.facts.Members = append(v.facts.Members, Member{Func: v.fn, Table: table, Key: value, Position: v.position(element)})
			}
		}
	case *types.Struct:
		for _, element := range lit.Elts {
			kv, ok := element.(*ast.KeyValueExpr)
			if !ok {
				continue
			}
			name, ok := kv.Key.(*ast.Ident)
			if !ok {
				continue
			}
			field := fieldNamed(t, name.Name)
			if field == nil {
				continue
			}
			if value, ok := v.value(kv.Value); ok {
				v.facts.Assignments = append(v.facts.Assignments, Assignment{Func: v.fn, Field: field, Value: value, Position: v.position(kv)})
			}
		}
	}
}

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

// seen reports whether lit was recorded already, and marks it.
func (v *factVisitor) seen(lit *ast.CompositeLit) bool {
	if v.recorded == nil {
		v.recorded = map[*ast.CompositeLit]bool{}
	}
	if v.recorded[lit] {
		return true
	}
	v.recorded[lit] = true
	return false
}

func fieldNamed(t *types.Struct, name string) *types.Var {
	for i := 0; i < t.NumFields(); i++ {
		if t.Field(i).Name() == name {
			return t.Field(i)
		}
	}
	return nil
}
