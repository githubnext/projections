package publicapi

// Passes: the steps that turn an Analysis into the API. Default is the go-public-api built-in; an extension is Default
// with passes of its own put before or after a named one, or one replaced.

import (
	"github.com/githubnext/projections/packages/extractors/sdk-go/extractor/passes"
)

// The default passes' names, in the order Default runs them.
const (
	// PassPackages adds each package the API covers: by default, each matched package other modules can import.
	PassPackages = "packages"
	// PassDeclarations adds each exported package-level constant, variable, function and type of those packages.
	PassDeclarations = "declarations"
	// PassMethods adds each exported method of those types: an interface's methods, or a type's method set.
	PassMethods = "methods"
	// PassFields adds each exported field a selector reaches on those structs, promoted ones included.
	PassFields = "fields"
)

// The kinds of the declarations the default passes add.
const (
	KindPackage  = "package"
	KindConstant = "constant"
	KindVariable = "variable"
	KindFunction = "function"
	KindType     = "type"
	KindMethod   = "method"
	KindField    = "field"
)

// Pass is one named step of a composition, over the API the passes build.
type Pass = passes.Pass[API]

// Passes is an ordered composition (extractor/passes): Before, After, Replace and Without compose it, and Check fails
// when it names a pass it doesn't have or has two passes with one name.
type Passes = passes.Passes[API]

// Default is the go-public-api built-in: the passes its inputs (options) describe. Its inputs choose only what is
// loaded, so every composition has the same passes.
func Default(Options) Passes {
	return Passes{
		Packages(Importable),
		Declarations(),
		Methods(),
		Fields(),
	}
}
