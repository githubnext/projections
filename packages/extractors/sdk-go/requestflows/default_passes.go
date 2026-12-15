package requestflows

// The default passes, in the order Default runs them.

import (
	"go/types"
	"strings"

	"github.com/githubnext/projections/packages/extractors/sdk-go/extractor"
)

// FlagChecks marks the module functions names name (as FunctionName spells them, or by full name) as flag checks, each
// its own provider: the pass inputs.flagChecks builds. A name that matches no function, or a function without a string
// parameter, marks nothing, as the input always has.
func FlagChecks(names ...string) Pass {
	return Pass{Name: PassFlagChecks, Run: func(flow *Flow) error {
		named := map[string]bool{}
		for _, name := range names {
			named[name] = true
		}
		for _, fn := range flow.f.order {
			if (named[flagCheckName(fn, flow.Module())] || named[fn.FullName()]) && flagKeyParam(fn) >= 0 {
				if err := flow.MarkFlagCheck(fn, displayName(fn)); err != nil {
					return err
				}
			}
		}
		return nil
	}}
}

// Flags follows flag keys through the module's own wrappers (see Analysis.MarkFlagCheck).
func Flags() Pass {
	return Pass{Name: PassFlags, Run: func(flow *Flow) error {
		flow.f.propagateFlags()
		flow.flagsFollowed = true
		return nil
	}}
}

// Routes adds each route the module registers as an entry point, running its handlers and then its middleware.
func Routes() Pass {
	return Pass{Name: PassRoutes, Run: func(flow *Flow) error {
		for _, r := range flow.f.routes() {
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
				flow.frameworks[name] = true
			}
			entry.Data = map[string]any{
				"method":     r.method,
				"path":       r.path,
				"framework":  strings.Join(names, ", "),
				"handler":    strings.Join(unique(handlerNames), ", "),
				"middleware": ordered(middlewareNames),
			}
			flow.add(entry)
		}
		return nil
	}}
}

// Reach decides which functions the entry points reach are drawn (see drawn), draws the calls between them, and draws
// each entry point calling its steps, with what it reaches.
func Reach() Pass {
	return Pass{Name: PassReach, Run: func(flow *Flow) error {
		core := flow.f
		roles := flow.roles()
		var literals []*fnFacts
		for _, entry := range flow.entries {
			for _, step := range entry.Steps {
				if step.lit != nil {
					literals = append(literals, step.lit)
				}
			}
		}
		flow.drawn = core.drawn(roles, literals)
		flow.folds = core.folds(flow.drawn)
		calls := func(from string) func(*types.Func) {
			return func(callee *types.Func) { flow.Graph.Relate("calls", from, flow.Component(callee, roles[callee]), nil) }
		}
		ignore := func(*fnFacts) {}
		for _, fn := range core.order {
			if flow.drawn[fn] {
				id := flow.Component(fn, roles[fn])
				flow.walkFolded(core.funcs[fn], ignore, calls(id))
			}
		}
		reaches := map[string]any{}
		for _, entry := range flow.entries {
			reached := map[string]bool{}
			add := func(facts *fnFacts) {
				for key := range core.reachedBy(facts) {
					reached[key] = true
				}
			}
			for _, step := range entry.Steps {
				switch {
				case step.Role == RoleHandler && step.Func != nil:
					flow.Graph.Relate("calls", entry.ID, flow.Component(step.Func, roles[step.Func]), map[string]any{"role": step.Role})
					if facts := core.funcs[step.Func]; facts != nil {
						add(facts)
					}
				case step.Func != nil && core.funcs[step.Func] != nil:
					flow.Graph.Relate("calls", entry.ID, flow.Component(step.Func, roles[step.Func]), map[string]any{"role": step.Role})
					add(core.funcs[step.Func])
				case step.lit != nil:
					flow.walkFolded(step.lit, ignore, calls(entry.ID))
					add(step.lit)
				}
			}
			entry.Reaches = core.systems(reached)
			reaches[entry.ID] = entry.Reaches
			if err := flow.drawEntry(entry); err != nil {
				return err
			}
		}
		flow.Metadata["reaches"] = reaches
		return nil
	}}
}

// Capabilities draws, from each drawn function and each entry point's literals (through the functions folded into
// them), the sinks they read, write and call and the flags they check.
func Capabilities() Pass {
	return Pass{Name: PassCapabilities, Run: func(flow *Flow) error {
		core := flow.f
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
			flow.Graph.Entity(&extractor.Entity{ID: id, Kind: s.kind, Label: system, Data: map[string]any{}}).Data["clients"] = sortedKeys(sinkClients[id])
			return id
		}
		uses := func(from string) func(*fnFacts) {
			return func(facts *fnFacts) {
				for _, key := range sortedKeys(facts.sinks) {
					access := facts.access[key]
					for _, kind := range []string{accessReads, accessWrites, accessCalls} {
						// A client's other calls (Prepare, Next, Close) are part of reading or writing it.
						if access[kind] && (kind != accessCalls || !access[accessReads] && !access[accessWrites]) {
							flow.Graph.Relate(kind, from, sinkID(key, facts.clients[key]), map[string]any{"sink": core.sinks[key].kind})
						}
					}
				}
				for _, key := range sortedKeys(facts.flags) {
					flagID := "flag:" + key
					flow.Graph.Entity(&extractor.Entity{ID: flagID, Kind: "flag", Label: key, Data: map[string]any{"provider": facts.flags[key]}})
					flow.Graph.Relate("gated-by", from, flagID, nil)
				}
			}
		}
		ignore := func(*types.Func) {}
		for _, fn := range core.order {
			if flow.drawn[fn] {
				flow.walkFolded(core.funcs[fn], uses("func:"+fn.FullName()), ignore)
			}
		}
		for _, entry := range flow.entries {
			for _, step := range entry.Steps {
				literal := step.lit != nil && (step.Role == RoleHandler || step.Func == nil || core.funcs[step.Func] == nil)
				if literal {
					flow.walkFolded(step.lit, uses(entry.ID), ignore)
				}
			}
		}
		return nil
	}}
}

// RouteGroups draws each route in a boundary with the routes that share its leading path segments, a route alone under
// its prefix in a group of its own (see groupRoutes).
func RouteGroups() Pass {
	return Pass{Name: PassRouteGroups, Run: func(flow *Flow) error {
		groupRoutes(flow.Graph, flow.entries)
		return nil
	}}
}
