package requestflows

// The default stages, in the order Default runs them.

import (
	"go/types"
	"strings"

	"github.com/githubnext/projections/packages/extractors/sdk-go/extractor"
)

// FlagChecks marks the module functions names name (as FunctionName spells them, or by full name) as flag checks, each
// its own provider: the stage inputs.flagChecks builds. A name that matches no function, or a function without a string
// parameter, marks nothing, as the input always has.
func FlagChecks(names ...string) Stage {
	return Stage{Name: StageFlagChecks, Run: func(cx *Context) error {
		named := map[string]bool{}
		for _, name := range names {
			named[name] = true
		}
		for _, fn := range cx.f.order {
			if (named[flagCheckName(fn, cx.Module())] || named[fn.FullName()]) && flagKeyParam(fn) >= 0 {
				if err := cx.MarkFlagCheck(fn, displayName(fn)); err != nil {
					return err
				}
			}
		}
		return nil
	}}
}

// Flags follows flag keys through the module's own wrappers (see Analysis.MarkFlagCheck).
func Flags() Stage {
	return Stage{Name: StageFlags, Run: func(cx *Context) error {
		cx.f.propagateFlags()
		cx.flagsFollowed = true
		return nil
	}}
}

// Routes adds each route the module registers as an entry point, running its handlers and then its middleware.
func Routes() Stage {
	return Stage{Name: StageRoutes, Run: func(cx *Context) error {
		for _, r := range cx.f.routes() {
			entry := &Entry{ID: routeID(r), Kind: "route", Label: r.method + " " + r.path, File: r.file, Line: r.line, route: r}
			var handlerNames, middlewareNames []string
			for _, h := range r.handlers {
				handlerNames = append(handlerNames, h.name)
				for _, fn := range h.funcs {
					entry.Steps = append(entry.Steps, Step{Role: RoleHandler, Func: fn})
				}
				for _, lit := range h.lits {
					entry.Steps = append(entry.Steps, Step{Role: RoleHandler, lit: lit})
				}
			}
			for _, m := range r.middleware {
				middlewareNames = append(middlewareNames, m.name)
				entry.Steps = append(entry.Steps, Step{Role: RoleMiddleware, Func: m.fn, lit: m.lit})
			}
			names := sortedKeys(r.frameworks)
			for _, name := range names {
				cx.frameworks[name] = true
			}
			entry.Data = map[string]any{
				"method":     r.method,
				"path":       r.path,
				"framework":  strings.Join(names, ", "),
				"handler":    strings.Join(unique(handlerNames), ", "),
				"middleware": ordered(middlewareNames),
			}
			cx.add(entry)
		}
		return nil
	}}
}

// Reach decides which functions the entry points reach are drawn (see drawn), draws the calls between them, and draws
// each entry point calling its steps, with what it reaches.
func Reach() Stage {
	return Stage{Name: StageReach, Run: func(cx *Context) error {
		core := cx.f
		roles := cx.roles()
		var literals []*fnFacts
		for _, entry := range cx.entries {
			for _, step := range entry.Steps {
				if step.lit != nil {
					literals = append(literals, step.lit)
				}
			}
		}
		cx.drawn = core.drawn(roles, literals)
		cx.folds = core.folds(cx.drawn)
		calls := func(from string) func(*types.Func) {
			return func(callee *types.Func) { cx.Graph.Relate("calls", from, cx.Component(callee, roles[callee]), nil) }
		}
		ignore := func(*fnFacts) {}
		for _, fn := range core.order {
			if cx.drawn[fn] {
				id := cx.Component(fn, roles[fn])
				cx.walkFolded(core.funcs[fn], ignore, calls(id))
			}
		}
		reaches := map[string]any{}
		for _, entry := range cx.entries {
			reached := map[string]bool{}
			add := func(facts *fnFacts) {
				for key := range core.reachedBy(facts) {
					reached[key] = true
				}
			}
			for _, step := range entry.Steps {
				switch {
				case step.Role == RoleHandler && step.Func != nil:
					cx.Graph.Relate("calls", entry.ID, cx.Component(step.Func, roles[step.Func]), map[string]any{"role": step.Role})
					if facts := core.funcs[step.Func]; facts != nil {
						add(facts)
					}
				case step.Func != nil && core.funcs[step.Func] != nil:
					cx.Graph.Relate("calls", entry.ID, cx.Component(step.Func, roles[step.Func]), map[string]any{"role": step.Role})
					add(core.funcs[step.Func])
				case step.lit != nil:
					cx.walkFolded(step.lit, ignore, calls(entry.ID))
					add(step.lit)
				}
			}
			entry.Reaches = core.systems(reached)
			reaches[entry.ID] = entry.Reaches
			if err := cx.drawEntry(entry); err != nil {
				return err
			}
		}
		cx.Metadata["reaches"] = reaches
		return nil
	}}
}

// Capabilities draws, from each drawn function and each entry point's literals (through the functions folded into
// them), the sinks they read, write and call and the flags they check.
func Capabilities() Stage {
	return Stage{Name: StageCapabilities, Run: func(cx *Context) error {
		core := cx.f
		sinkClients := map[string]map[string]bool{}
		sinkID := func(key string, clients map[string]bool) string {
			s := core.sinks[key]
			system := core.system(s)
			id := "sink:" + s.kind + ":" + slug(system)
			if sinkClients[id] == nil {
				sinkClients[id] = map[string]bool{}
			}
			for client := range clients {
				sinkClients[id][client] = true
			}
			cx.Graph.Entity(&extractor.Entity{ID: id, Kind: s.kind, Label: system, Data: map[string]any{}}).Data["clients"] = sortedKeys(sinkClients[id])
			return id
		}
		uses := func(from string) func(*fnFacts) {
			return func(facts *fnFacts) {
				for _, key := range sortedKeys(facts.sinks) {
					access := facts.access[key]
					for _, kind := range []string{accessReads, accessWrites, accessCalls} {
						// A client's other calls (Prepare, Next, Close) are part of reading or writing it.
						if access[kind] && (kind != accessCalls || !access[accessReads] && !access[accessWrites]) {
							cx.Graph.Relate(kind, from, sinkID(key, facts.clients[key]), map[string]any{"sink": core.sinks[key].kind})
						}
					}
				}
				for _, key := range sortedKeys(facts.flags) {
					flagID := "flag:" + key
					cx.Graph.Entity(&extractor.Entity{ID: flagID, Kind: "flag", Label: key, Data: map[string]any{"provider": facts.flags[key]}})
					cx.Graph.Relate("gated-by", from, flagID, nil)
				}
			}
		}
		ignore := func(*types.Func) {}
		for _, fn := range core.order {
			if cx.drawn[fn] {
				cx.walkFolded(core.funcs[fn], uses("func:"+fn.FullName()), ignore)
			}
		}
		for _, entry := range cx.entries {
			for _, step := range entry.Steps {
				literal := step.lit != nil && (step.Role == RoleHandler || step.Func == nil || core.funcs[step.Func] == nil)
				if literal {
					cx.walkFolded(step.lit, uses(entry.ID), ignore)
				}
			}
		}
		return nil
	}}
}

// RouteGroups draws each route in a boundary with the routes that share its leading path segments, a route alone under
// its prefix in a group of its own (see groupRoutes).
func RouteGroups() Stage {
	return Stage{Name: StageRouteGroups, Run: func(cx *Context) error {
		groupRoutes(cx.Graph, cx.entries)
		return nil
	}}
}
