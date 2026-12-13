package requestflows

// Tables, field assignments and goroutines.

import (
	"go/ast"
	"go/token"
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
			v.record(element, table)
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

// record records a table's element that is a struct literal (`{Method: "GET", Path: "/items"}`, or `&Route{…}`) as a
// Record of the fields given a constant or function.
func (v *factVisitor) record(element ast.Expr, table types.Object) {
	element = unparen(element)
	if unary, ok := element.(*ast.UnaryExpr); ok && unary.Op == token.AND {
		element = unparen(unary.X)
	}
	lit, ok := element.(*ast.CompositeLit)
	if !ok {
		return
	}
	tv, ok := v.info.Types[lit]
	if !ok {
		return
	}
	rowType := tv.Type
	if pointer, ok := rowType.Underlying().(*types.Pointer); ok {
		// An elided `[]*Route{{…}}` element is typed *Route.
		rowType = pointer.Elem()
	}
	structure, ok := rowType.Underlying().(*types.Struct)
	if !ok {
		return
	}
	record := Record{Func: v.fn, Table: table, Type: rowType, Position: v.position(lit)}
	for i, element := range lit.Elts {
		field, value := (*types.Var)(nil), element
		if kv, ok := element.(*ast.KeyValueExpr); ok {
			if name, ok := kv.Key.(*ast.Ident); ok {
				field = fieldNamed(structure, name.Name)
			}
			value = kv.Value
		} else if i < structure.NumFields() {
			field = structure.Field(i)
		}
		if field == nil {
			continue
		}
		if value, ok := v.value(value); ok {
			record.Fields = append(record.Fields, RecordField{Field: field, Value: value})
		}
	}
	v.facts.Records = append(v.facts.Records, record)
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
