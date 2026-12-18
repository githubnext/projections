package publicapi

// The methods and fields stages: what a selector reaches on each named type of the API.

import (
	"fmt"
	"go/types"
	"sort"
	"strings"
)

// maxEmbeddingDepth is how deep the fields stage follows embedded structs for promoted fields.
const maxEmbeddingDepth = 8

// namedTypes are the API's named (non-alias) type declarations, each with its type.
func namedTypes(api *API) []namedType {
	var out []namedType
	for _, d := range api.Declarations() {
		object, ok := d.Object.(*types.TypeName)
		if d.Kind != KindType || !ok || object.IsAlias() {
			continue
		}
		if named, ok := object.Type().(*types.Named); ok {
			out = append(out, namedType{d, named})
		}
	}
	return out
}

type namedType struct {
	*Declaration
	named *types.Named
}

// Methods adds each exported method of each named type the API declares: an interface's methods, or the methods of
// the type's pointer's method set, each with the receiver it needs and whether it is promoted from an embedded field.
func Methods() Stage {
	return Stage{Name: StageMethods, Run: func(api *API) error {
		for _, t := range namedTypes(api) {
			if err := methods(api, t); err != nil {
				return err
			}
		}
		return nil
	}}
}

func methods(api *API, t namedType) error {
	qualify := Qualifier(t.Package)
	if iface, ok := t.named.Underlying().(*types.Interface); ok {
		for i := 0; i < iface.NumMethods(); i++ {
			method := iface.Method(i)
			if !method.Exported() {
				continue
			}
			signature := method.Type().(*types.Signature)
			err := api.Add(&Declaration{ID: t.ID + "." + method.Name(), Kind: KindMethod, Label: method.Name(),
				Signature: method.Name() + strings.TrimPrefix(types.TypeString(signature, qualify), "func"),
				Contract:  Contract("method", "method", map[string]any{"type": TypeRef(TypeText(Unnamed(signature), qualify)), "abstract": true}),
				Package:   t.Package, Object: method, Parent: t.ID, Position: method.Pos()})
			if err != nil {
				return err
			}
		}
		return nil
	}
	name := t.named.Obj().Name()
	values := types.NewMethodSet(t.named)
	pointers := types.NewMethodSet(types.NewPointer(t.named))
	for i := 0; i < pointers.Len(); i++ {
		selection := pointers.At(i)
		method := selection.Obj().(*types.Func)
		if !method.Exported() {
			continue
		}
		receiver := "pointer"
		if values.Lookup(method.Pkg(), method.Name()) != nil {
			receiver = "value"
		}
		signature := method.Type().(*types.Signature)
		shown := types.TypeString(signature, qualify)
		prefix := "*" + name
		if receiver == "value" {
			prefix = name
		}
		err := api.Add(&Declaration{ID: t.ID + "." + method.Name(), Kind: KindMethod, Label: method.Name(),
			Signature: fmt.Sprintf("func (%s) %s%s", prefix, method.Name(), strings.TrimPrefix(shown, "func")),
			Contract: Contract("method", "method", map[string]any{"type": TypeRef(TypeText(Unnamed(signature), qualify)),
				"native": map[string]any{"receiver": receiver, "promoted": len(selection.Index()) > 1}}),
			Package: t.Package, Object: method, Parent: t.ID, Position: method.Pos()})
		if err != nil {
			return err
		}
	}
	return nil
}

// Fields adds every exported field a selector reaches on each struct the API declares: its own fields, and fields
// promoted through embedded structs.
func Fields() Stage {
	return Stage{Name: StageFields, Run: func(api *API) error {
		for _, t := range namedTypes(api) {
			if structure, ok := t.named.Underlying().(*types.Struct); ok {
				if err := fields(api, t, structure); err != nil {
					return err
				}
			}
		}
		return nil
	}}
}

func fields(api *API, t namedType, structure *types.Struct) error {
	qualify := Qualifier(t.Package)
	names := map[string]bool{}
	var collect func(*types.Struct, int)
	collect = func(s *types.Struct, depth int) {
		for i := 0; i < s.NumFields(); i++ {
			field := s.Field(i)
			names[field.Name()] = true
			if field.Embedded() && depth < maxEmbeddingDepth {
				embedded := field.Type()
				if pointer, ok := embedded.(*types.Pointer); ok {
					embedded = pointer.Elem()
				}
				if inner, ok := embedded.Underlying().(*types.Struct); ok {
					collect(inner, depth+1)
				}
			}
		}
	}
	collect(structure, 0)
	sorted := make([]string, 0, len(names))
	for name := range names {
		sorted = append(sorted, name)
	}
	sort.Strings(sorted)
	for _, name := range sorted {
		object, index, _ := types.LookupFieldOrMethod(t.named, true, t.named.Obj().Pkg(), name)
		field, ok := object.(*types.Var)
		if !ok || !field.IsField() || !field.Exported() {
			continue
		}
		typ := types.TypeString(field.Type(), qualify)
		signature := fmt.Sprintf("%s %s", name, typ)
		if field.Embedded() {
			signature = typ
		}
		err := api.Add(&Declaration{ID: t.ID + "." + name, Kind: KindField, Label: name, Signature: signature,
			Contract: Contract("field", "field", map[string]any{"type": TypeRef(TypeText(field.Type(), qualify)),
				"native": map[string]any{"embedded": field.Embedded(), "promoted": len(index) > 1}}),
			Package: t.Package, Object: field, Parent: t.ID, Position: field.Pos()})
		if err != nil {
			return err
		}
	}
	return nil
}
