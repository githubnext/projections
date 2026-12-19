package requestflows

// Passes: the steps that turn an Analysis into an extraction. Default is the go-request-flows built-in; an extension
// is Default with passes of its own put before or after a named one, or one replaced.

import (
	"github.com/githubnext/projections/packages/extractors/sdk-go/extractor/passes"
)

// The default passes' names, in the order Default runs them.
const (
	// PassFlagChecks marks the functions Options.FlagChecks names as flag checks: sugar over Analysis.MarkFlagCheck.
	PassFlagChecks = "flag-checks"
	// PassFlags follows flag keys through the module's own wrappers, so each function checks the flags its calls name.
	PassFlags = "flags"
	// PassRoutes adds each route as an entry point.
	PassRoutes = "routes"
	// PassReach draws each entry point, the functions it reaches (those with one caller in their package folded into
	// it) and the calls between them.
	PassReach = "reach"
	// PassCapabilities draws what each drawn function and literal reads, writes and calls (sinks) and the flags it
	// checks.
	PassCapabilities = "capabilities"
	// PassRouteGroups draws each route in a boundary with the routes that share its leading path segments, even alone.
	PassRouteGroups = "route-groups"
	// PassDetail draws each package as one component when Options.Detail is DetailPackages.
	PassDetail = "detail"
)

// Pass is one named step of a composition, over the Flow the passes build.
type Pass = passes.Pass[Flow]

// Passes is an ordered composition (extractor/passes): Before, After, Replace and Without compose it, and Check fails
// when it names a pass it doesn't have or has two passes with one name.
type Passes = passes.Passes[Flow]

// Default is the go-request-flows built-in: the passes its inputs (options) describe.
func Default(options Options) Passes {
	return Passes{
		FlagChecks(options.FlagChecks...),
		Flags(),
		Routes(),
		Reach(),
		Capabilities(),
		RouteGroups(),
		Detail(options.Detail),
	}
}
