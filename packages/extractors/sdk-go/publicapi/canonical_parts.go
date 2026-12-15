package publicapi

// The parts of composite types the contract's text rewrites: instances, parameter lists, structs and interfaces.

import (
	"go/token"
	"go/types"
)

// aliasInstance is an instantiated generic alias (Values[any]) with its type arguments rewritten, still spelled by its
// name, or the alias itself.
func aliasInstance(t *types.Alias) types.Type {
	return instantiated(t, t.Origin(), t.TypeArgs())
}

// instance is a named type with its type arguments rewritten, or the type itself.
func instance(t *types.Named) types.Type {
	return instantiated(t, t.Origin(), t.TypeArgs())
}

// instantiated is generic origin instantiated with args rewritten, or t, its instance with them as they are, when
// none changes.
func instantiated(t, origin types.Type, args *types.TypeList) types.Type {
	list := make([]types.Type, args.Len())
	changed := false
	for i := range list {
		list[i] = canonicalType(args.At(i))
		changed = changed || list[i] != args.At(i)
	}
	if !changed {
		return t
	}
	rewritten, err := types.Instantiate(nil, origin, list, false)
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
