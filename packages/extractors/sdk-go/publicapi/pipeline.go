package publicapi

// Stages: the steps that turn an Analysis into the API. Default is the go-public-api built-in; an extension is Default
// with stages of its own put before or after a named one, or one replaced.

import (
	"github.com/githubnext/projections/packages/extractors/sdk-go/extractor/pipeline"
)

// The default stages' names, in the order Default runs them.
const (
	// StagePackages adds each package the API covers: by default, each matched package other modules can import.
	StagePackages = "go-public-api/packages"
	// StageDeclarations adds each exported package-level constant, variable, function and type of those packages.
	StageDeclarations = "go-public-api/declarations"
	// StageMethods adds each exported method of those types: an interface's methods, or a type's method set.
	StageMethods = "go-public-api/methods"
	// StageFields adds each exported field a selector reaches on those structs, promoted ones included.
	StageFields = "go-public-api/fields"
)

// The kinds of the declarations the default stages add.
const (
	KindPackage  = "package"
	KindConstant = "constant"
	KindVariable = "variable"
	KindFunction = "function"
	KindType     = "type"
	KindMethod   = "method"
	KindField    = "field"
)

// Stage is one named step of a composition, over the API the stages build.
type Stage = pipeline.Stage[API]

// Pipeline is an ordered list of stages: Before, After, Replace and Without compose it, and Check fails
// when it names a stage it doesn't have or has two stages with one name.
type Pipeline = pipeline.Pipeline[API]

// Default is the go-public-api built-in: the stages its inputs (options) describe. Its inputs choose only what is
// loaded, so every composition has the same stages.
func Default(Options) Pipeline {
	return Pipeline{
		Packages(Importable),
		Declarations(),
		Methods(),
		Fields(),
	}
}
