package main

// The text of types as api contracts compare them: one spelling for one type.

import (
	"go/token"
	"go/types"
	"strings"
)

// typeText is t's text as the compatibility contract compares it. go/types prints the predeclared any as any and the
// empty interface as interface{}, as the source wrote each, though they are one type, so each any becomes the empty
// interface it stands for first. A package's own type named any, and struct tags, are kept as they are. Display text
// keeps the source's spelling.
func typeText(t types.Type, qualify types.Qualifier) string {
	signature, ok := t.(*types.Signature)
	if !ok || signature.TypeParams().Len() == 0 {
		return types.TypeString(canonicalType(t), qualify)
	}
	// A generic signature's type parameters are bound to it, so it can't be rebuilt: its type parameters, then the
	// rest as a signature without them.
	params := make([]string, signature.TypeParams().Len())
	for i := range params {
		param := signature.TypeParams().At(i)
		params[i] = param.Obj().Name() + " " + types.TypeString(canonicalType(param.Constraint()), qualify)
	}
	rest := types.NewSignatureType(nil, nil, nil, signature.Params(), signature.Results(), signature.Variadic())
	return "func[" + strings.Join(params, ", ") + "]" + strings.TrimPrefix(types.TypeString(canonicalType(rest), qualify), "func")
}

// canonicalType is t with each use of the predeclared any replaced by the empty interface, or t itself when it has
// none. Named types and other aliases print by name, so only their type arguments are rewritten.
func canonicalType(t types.Type) types.Type {
	switch t := t.(type) {
	case *types.Alias:
		// The universe's any (no package), however the checker represents it; a package's own any is kept.
		if t.Obj().Pkg() == nil && t.Obj().Name() == "any" {
			return types.NewInterfaceType(nil, nil).Complete()
		}
		return aliasInstance(t)
	case *types.Named:
		return instance(t)
	case *types.Pointer:
		if elem := canonicalType(t.Elem()); elem != t.Elem() {
			return types.NewPointer(elem)
		}
	case *types.Slice:
		if elem := canonicalType(t.Elem()); elem != t.Elem() {
			return types.NewSlice(elem)
		}
	case *types.Array:
		if elem := canonicalType(t.Elem()); elem != t.Elem() {
			return types.NewArray(elem, t.Len())
		}
	case *types.Map:
		key, elem := canonicalType(t.Key()), canonicalType(t.Elem())
		if key != t.Key() || elem != t.Elem() {
			return types.NewMap(key, elem)
		}
	case *types.Chan:
		if elem := canonicalType(t.Elem()); elem != t.Elem() {
			return types.NewChan(t.Dir(), elem)
		}
	case *types.Signature:
		if t.TypeParams().Len() > 0 {
			return t
		}
		params, results := tuple(t.Params()), tuple(t.Results())
		if params != t.Params() || results != t.Results() {
			return types.NewSignatureType(nil, nil, nil, params, results, t.Variadic())
		}
	case *types.Struct:
		return structType(t)
	case *types.Interface:
		return interfaceType(t)
	case *types.Union:
		terms := make([]*types.Term, t.Len())
		changed := false
		for i := range terms {
			term := t.Term(i)
			typ := canonicalType(term.Type())
			changed = changed || typ != term.Type()
			terms[i] = types.NewTerm(term.Tilde(), typ)
		}
		if changed {
			return types.NewUnion(terms)
		}
	}
	return t
}

// aliasInstance is an instantiated generic alias (Values[any]) with its type arguments rewritten, still spelled by its
// name, or the alias itself.
func aliasInstance(t *types.Alias) types.Type {
	args := t.TypeArgs()
	if args.Len() == 0 {
		return t
	}
	list := make([]types.Type, args.Len())
	changed := false
	for i := range list {
		list[i] = canonicalType(args.At(i))
		changed = changed || list[i] != args.At(i)
	}
	if !changed {
		return t
	}
	rewritten, err := types.Instantiate(nil, t.Origin(), list, false)
	if err != nil {
		return t
	}
	return rewritten
}

// instance is a named type with its type arguments rewritten, or the type itself.
func instance(t *types.Named) types.Type {
	args := t.TypeArgs()
	list := make([]types.Type, args.Len())
	changed := false
	for i := range list {
		list[i] = canonicalType(args.At(i))
		changed = changed || list[i] != args.At(i)
	}
	if !changed {
		return t
	}
	rewritten, err := types.Instantiate(nil, t.Origin(), list, false)
	if err != nil {
		return t
	}
	return rewritten
}

// tuple is a parameter or result list with its types rewritten, or the list itself.
func tuple(list *types.Tuple) *types.Tuple {
	if list == nil {
		return nil
	}
	variables := make([]*types.Var, list.Len())
	changed := false
	for i := range variables {
		variable := list.At(i)
		typ := canonicalType(variable.Type())
		changed = changed || typ != variable.Type()
		variables[i] = types.NewParam(token.NoPos, variable.Pkg(), variable.Name(), typ)
	}
	if !changed {
		return list
	}
	return types.NewTuple(variables...)
}

// structType is a struct with its fields' types rewritten, its tags and embedding kept, or the struct itself.
func structType(t *types.Struct) types.Type {
	fields := make([]*types.Var, t.NumFields())
	tags := make([]string, t.NumFields())
	changed := false
	for i := range fields {
		field := t.Field(i)
		typ := canonicalType(field.Type())
		changed = changed || typ != field.Type()
		fields[i] = types.NewField(token.NoPos, field.Pkg(), field.Name(), typ, field.Embedded())
		tags[i] = t.Tag(i)
	}
	if !changed {
		return t
	}
	return types.NewStruct(fields, tags)
}

// interfaceType is an interface with its methods' and embedded types rewritten, or the interface itself. The empty
// interface is written interface{}, since a checker without aliases represents the universe's any as one that
// prints any; an abbreviated constraint (~[]T) stays abbreviated.
func interfaceType(t *types.Interface) types.Type {
	if t.NumExplicitMethods() == 0 && t.NumEmbeddeds() == 0 {
		return types.NewInterfaceType(nil, nil).Complete()
	}
	methods := make([]*types.Func, t.NumExplicitMethods())
	embedded := make([]types.Type, t.NumEmbeddeds())
	changed := false
	for i := range methods {
		method := t.ExplicitMethod(i)
		signature := method.Type().(*types.Signature)
		params, results := tuple(signature.Params()), tuple(signature.Results())
		changed = changed || params != signature.Params() || results != signature.Results()
		// A new interface takes its methods and sets their receivers, so each is a new method without one.
		methods[i] = types.NewFunc(token.NoPos, method.Pkg(), method.Name(), types.NewSignatureType(nil, nil, nil, params, results, signature.Variadic()))
	}
	for i := range embedded {
		embedded[i] = canonicalType(t.EmbeddedType(i))
		changed = changed || embedded[i] != t.EmbeddedType(i)
	}
	if !changed {
		return t
	}
	rewritten := types.NewInterfaceType(methods, embedded)
	if t.IsImplicit() {
		rewritten.MarkImplicit()
	}
	return rewritten.Complete()
}
