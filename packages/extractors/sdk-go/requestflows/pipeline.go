package requestflows

// Stages: the steps that turn an Analysis into an extraction. Default is the go-request-flows built-in; an extension
// is Default with stages of its own put before or after a named one, or one replaced.

import (
	"github.com/githubnext/projections/packages/extractors/sdk-go/extractor/pipeline"
)

// The default stages' names, in the order Default runs them.
const (
	// StageFlagChecks marks the functions Options.FlagChecks names as flag checks: sugar over Analysis.MarkFlagCheck.
	StageFlagChecks = "go-request-flows/flag-checks"
	// StageFlags follows flag keys through the module's own wrappers, so each function checks the flags its calls name.
	StageFlags = "go-request-flows/flags"
	// StageRoutes adds each route as an entry point.
	StageRoutes = "go-request-flows/routes"
	// StageReach draws each entry point, the functions it reaches (those with one caller in their package folded into
	// it) and the calls between them.
	StageReach = "go-request-flows/reach"
	// StageCapabilities draws what each drawn function and literal reads, writes and calls (sinks) and the flags it
	// checks.
	StageCapabilities = "go-request-flows/capabilities"
	// StageRouteGroups draws each route in a boundary with the routes that share its leading path segments, even alone.
	StageRouteGroups = "go-request-flows/route-groups"
	// StageDetail draws each package as one component when Options.Detail is DetailPackages.
	StageDetail = "go-request-flows/detail"
)

// Stage is one named step of a composition, over the Context the stages build.
type Stage = pipeline.Stage[Context]

// Pipeline is an ordered list of stages: Before, After, Replace and Without compose it, and Check fails
// when it names a stage it doesn't have or has two stages with one name.
type Pipeline = pipeline.Pipeline[Context]

// Default is the go-request-flows built-in: the stages its inputs (options) describe.
func Default(options Options) Pipeline {
	return Pipeline{
		FlagChecks(options.FlagChecks...),
		Flags(),
		Routes(),
		Reach(),
		Capabilities(),
		RouteGroups(),
		Detail(options.Detail),
	}
}
