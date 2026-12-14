package publicapi

// The text of types as api contracts compare them: one spelling for one type.

import (
	"go/types"
	"strings"
)

// TypeText is t's text as the compatibility contract compares it. go/types prints the predeclared any as any and the
// empty interface as interface{}, as the source wrote each, though they are one type, so each any becomes the empty
// interface it stands for first. A package's own type named any, and struct tags, are kept as they are. Display text
// keeps the source's spelling.
func TypeText(t types.Type, qualify types.Qualifier) string {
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
