package publicapi

// The packages and declarations stages: which packages the API covers, and their exported package-level declarations.

import (
	"fmt"
	"go/types"
	"strings"
)

// testOnly reports whether the package is a directory of only _test.go files,
// whose tests are in the package or in an external `x_test` one. `go list ./...`
// matches such a directory but compiles none of its files, so go/types checks
// no files and leaves the package unnamed: there is nothing to import.
func testOnly(pkg *types.Package) bool {
	return pkg.Name() == ""
}

// Importable reports whether other modules can import the package: not a
// test-only directory, a `main` package or one under `internal/`. External test
// packages are never loaded, since `go list` without `-test` doesn't compile them.
// It is the built-in's choice of the packages its API covers.
func Importable(pkg *types.Package) bool {
	if testOnly(pkg) || pkg.Name() == "main" {
		return false
	}
	for _, segment := range strings.Split(pkg.Path(), "/") {
		if segment == "internal" {
			return false
		}
	}
	return true
}

// Packages adds each matched package that covered reports as part of the API, in `go list` order: the packages stage.
// The built-in's is Packages(Importable); a convention of which packages are published is Packages with a choice of
// its own, in its place.
func Packages(covered func(*types.Package) bool) Stage {
	return Stage{Name: StagePackages, Run: func(api *API) error {
		for _, pkg := range api.Program.Packages {
			if !covered(pkg) {
				continue
			}
			err := api.Add(&Declaration{ID: PackageID(pkg), Kind: KindPackage, Label: pkg.Path(), Signature: "package " + pkg.Name(),
				Contract: Contract("package", "package", nil), Package: pkg})
			if err != nil {
				return err
			}
		}
		return nil
	}}
}

// PackageID is the ID of pkg's declaration: `go:` and its import path.
func PackageID(pkg *types.Package) string {
	return "go:" + pkg.Path()
}

// Declarations adds each exported package-level constant, variable, function and type of each package the API covers:
// the declarations stage.
func Declarations() Stage {
	return Stage{Name: StageDeclarations, Run: func(api *API) error {
		for _, pkg := range api.Packages() {
			if err := declarations(api, pkg); err != nil {
				return err
			}
		}
		return nil
	}}
}

// declarations adds the exported package-level declarations of the package declared by pkg.
func declarations(api *API, pkg *Declaration) error {
	scope := pkg.Package.Scope()
	qualify := Qualifier(pkg.Package)
	interfaces := Interfaces(pkg.Package)
	for _, name := range scope.Names() {
		object := scope.Lookup(name)
		if !object.Exported() {
			continue
		}
		d := &Declaration{ID: pkg.ID + "." + name, Label: name, Package: pkg.Package, Object: object, Parent: pkg.ID, Position: object.Pos()}
		switch object := object.(type) {
		case *types.Const:
			d.Kind = KindConstant
			typ := types.TypeString(object.Type(), qualify)
			d.Signature = fmt.Sprintf("const %s %s = %s", name, typ, object.Val().String())
			if basic, ok := object.Type().(*types.Basic); ok && basic.Info()&types.IsUntyped != 0 {
				d.Signature = fmt.Sprintf("const %s = %s", name, object.Val().String())
			}
			d.Contract = Contract("constant", "const", map[string]any{"type": TypeRef(TypeText(object.Type(), qualify)), "value": object.Val().ExactString()})
		case *types.Var:
			d.Kind = KindVariable
			d.Signature = fmt.Sprintf("var %s %s", name, types.TypeString(object.Type(), qualify))
			d.Contract = Contract("variable", "var", map[string]any{"type": TypeRef(TypeText(object.Type(), qualify))})
		case *types.Func:
			d.Kind = KindFunction
			d.Signature = types.ObjectString(object, qualify)
			d.Contract = Contract("function", "func", map[string]any{"type": TypeRef(TypeText(Unnamed(object.Type().(*types.Signature)), qualify))})
		case *types.TypeName:
			if !typeName(d, object, qualify, interfaces) {
				continue
			}
		default:
			continue
		}
		if err := api.Add(d); err != nil {
			return err
		}
	}
	return nil
}

// Interfaces are the package's exported, non-generic interfaces with methods, in scope order: those a type's
// supertypes name when it or its pointer implements them.
func Interfaces(pkg *types.Package) []*types.Named {
	interfaces := []*types.Named{}
	for _, name := range pkg.Scope().Names() {
		if named, ok := pkg.Scope().Lookup(name).(*types.TypeName); ok && named.Exported() && !named.IsAlias() {
			if t, ok := named.Type().(*types.Named); ok {
				if iface, ok := t.Underlying().(*types.Interface); ok && iface.NumMethods() > 0 && t.TypeParams().Len() == 0 {
					interfaces = append(interfaces, t)
				}
			}
		}
	}
	return interfaces
}

// typeName fills in d for a type name, an alias or a named type, and reports whether it is one.
func typeName(d *Declaration, object *types.TypeName, qualify types.Qualifier, interfaces []*types.Named) bool {
	name := object.Name()
	d.Kind = KindType
	if object.IsAlias() {
		aliased := types.Unalias(object.Type())
		d.Signature = fmt.Sprintf("type %s = %s", name, types.TypeString(aliased, qualify))
		d.Contract = Contract("alias", "type", map[string]any{"type": TypeRef(TypeText(aliased, qualify))})
		return true
	}
	named, ok := object.Type().(*types.Named)
	if !ok {
		return false
	}
	underlying := named.Underlying()
	params := typeParams(named.TypeParams(), qualify)
	native := map[string]any{"comparable": types.Comparable(named)}
	facts := map[string]any{"typeParameters": typeParamFacts(named.TypeParams(), qualify), "native": native}
	declaration := "type"
	switch u := underlying.(type) {
	case *types.Struct:
		declaration = "struct"
		d.Signature = fmt.Sprintf("type %s%s struct", name, params)
	case *types.Interface:
		declaration = "interface"
		// Only the package can implement an interface with unexported methods (others only by embedding).
		unexported := false
		for i := 0; i < u.NumMethods(); i++ {
			if !u.Method(i).Exported() {
				unexported = true
			}
		}
		facts["sealed"] = unexported
		d.Signature = fmt.Sprintf("type %s%s interface", name, params)
	default:
		native["underlying"] = kindOf(underlying)
		facts["underlying"] = TypeText(underlying, qualify)
		if basic, ok := underlying.(*types.Basic); ok && basic.Info()&types.IsNumeric != 0 {
			native["numeric"] = map[string]any{"family": family(basic), "size32": sizes32.Sizeof(basic), "size64": sizes64.Sizeof(basic)}
		}
		if channel, ok := underlying.(*types.Chan); ok {
			native["channel"] = map[string]any{"dir": direction(channel.Dir()), "elem": TypeText(channel.Elem(), qualify)}
		}
		d.Signature = fmt.Sprintf("type %s%s %s", name, params, types.TypeString(underlying, qualify))
	}
	if named.TypeParams().Len() == 0 {
		facts["supertypes"] = supertypes(named, interfaces)
	}
	d.Contract = Contract(declaration, "type", facts)
	return true
}

// sizes32 and sizes64 are the gc compiler's sizes on a 32-bit and a 64-bit platform, which a numeric type's contract
// records.
var (
	sizes32 = types.SizesFor("gc", "386")
	sizes64 = types.SizesFor("gc", "amd64")
)

// supertypes are the interfaces of interfaces named or its pointer implements, other than itself.
func supertypes(named *types.Named, interfaces []*types.Named) []any {
	implements := []any{}
	for _, candidate := range interfaces {
		if candidate == named {
			continue
		}
		iface := candidate.Underlying().(*types.Interface)
		if types.Implements(named, iface) || types.Implements(types.NewPointer(named), iface) {
			implements = append(implements, map[string]any{"relation": "implements", "type": candidate.Obj().Name()})
		}
	}
	return implements
}
