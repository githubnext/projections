package requestflows

// Convention facts: what a module's code says about its own conventions in constants, tables and fields, gathered while
// each package's syntax is loaded, so an extension never parses the module again. A team whose convention is "a tool is
// read-only when its constant is in this predicate's case list" reads Tests; "a handler is registered by putting it in
// this map" reads Members; "a service is wired by assigning this field" reads Fields.

import (
	"go/ast"
	"go/constant"
	"go/token"
	"go/types"

	"github.com/githubnext/projections/packages/extractors/sdk-go/goprogram"
)

// Value is a constant or a function an expression names: Text is a constant's value (a string's contents, unquoted),
// Constant the named constant it came from (nil for a literal), Func the function or method value it names.
type Value struct {
	Text     string
	Constant *types.Const
	Func     *types.Func
}

// Test is one comparison of an expression against constants: a `case` of a switch on it (`switch name { case a, b: }`,
// or `switch { case x == a || x == b: }`), or `==` tests joined by `||` (`return x == a || x == b`, `if x == a {}`).
type Test struct {
	// Func is the declared function the test is in.
	Func *types.Func
	// Subject is the tested expression as written (`name`, `call.ToolName`), and Values the constants it is tested
	// against, in source order.
	Subject string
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

// Field is one struct field given a constant or a function: `x.Field = v`, or `T{Field: v}`.
type Field struct {
	// Func is the declared function the assignment is in, or nil for a package-level one.
	Func     *types.Func
	Field    *types.Var
	Value    Value
	Position token.Position
}

// Facts are a module's convention facts, in the order its packages were loaded and, within a package, source order.
type Facts struct {
	Tests   []Test
	Members []Member
	Fields  []Field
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

// factVisitor gathers one package's facts.
type factVisitor struct {
	facts   *Facts
	program *goprogram.Program
	info    *types.Info
	fn      *types.Func
	// recorded are the literals recorded already (see composite).
	recorded map[*ast.CompositeLit]bool
}

func (f *Facts) visit(program *goprogram.Program, pkg *types.Package, files []*ast.File, info *types.Info) {
	if testSupport(pkg) {
		return
	}
	v := &factVisitor{facts: f, program: program, info: info}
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
			if fn := staticCallee(v.info, call); fn != nil && fn.Pkg() != nil && v.program.Matched[fn.Pkg().Path()] && !seen[fn] {
				seen[fn] = true
				out = append(out, fn)
			}
		}
		return true
	})
	return out
}

func (v *factVisitor) text(expr ast.Expr) string { return types.ExprString(unparen(expr)) }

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
				v.facts.Tests = append(v.facts.Tests, Test{Func: v.fn, Subject: v.text(node.Tag), Values: values, Calls: v.calls(body),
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
			text := v.text(subject)
			at, seen := index[text]
			if !seen {
				at = len(out)
				index[text] = at
				out = append(out, Test{Func: v.fn, Subject: text})
			}
			out[at].Values = append(out[at].Values, value)
		}
	}
	collect(expr)
	return out
}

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
			v.facts.Fields = append(v.facts.Fields, Field{Func: v.fn, Field: field, Value: value, Position: v.position(node)})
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
				v.facts.Fields = append(v.facts.Fields, Field{Func: v.fn, Field: field, Value: value, Position: v.position(kv)})
			}
		}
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
