package requestflows

// Passes: the steps that turn an Analysis into an extraction. Default is the go-request-flows built-in; an extension
// is Default with passes of its own put before or after a named one, or one replaced.

import (
	"fmt"
	"go/types"
	"path/filepath"
	"slices"
	"strings"

	"github.com/githubnext/projections/packages/extractors/sdk-go/extractor"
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
	// PassRouteGroups groups routes that share their leading path segments in a boundary.
	PassRouteGroups = "route-groups"
	// PassDetail draws each package as one component when Options.Detail is DetailPackages.
	PassDetail = "detail"
)

// Pass is one named step of a composition.
type Pass struct {
	Name string
	Run  func(*Flow) error
}

// Passes is an ordered composition.
type Passes []Pass

// index is the position of the pass named name, or -1.
func (p Passes) index(name string) int {
	for i, pass := range p {
		if pass.Name == name {
			return i
		}
	}
	return -1
}

// Before is p with add inserted before the pass named name. Without one, the composition fails when it runs, naming the
// passes it has.
func (p Passes) Before(name string, add ...Pass) Passes {
	at := p.index(name)
	if at < 0 {
		return append(slices.Clone(p), p.missing("before", name))
	}
	return slices.Concat(p[:at], add, p[at:])
}

// After is p with add inserted after the pass named name. Without one, the composition fails when it runs.
func (p Passes) After(name string, add ...Pass) Passes {
	at := p.index(name)
	if at < 0 {
		return append(slices.Clone(p), p.missing("after", name))
	}
	return slices.Concat(p[:at+1], add, p[at+1:])
}

// Replace is p with the pass named name replaced by with. Without one, the composition fails when it runs.
func (p Passes) Replace(name string, with Pass) Passes {
	at := p.index(name)
	if at < 0 {
		return append(slices.Clone(p), p.missing("in place of", name))
	}
	out := slices.Clone(p)
	out[at] = with
	return out
}

// Without is p without the pass named name. Without one, the composition fails when it runs.
func (p Passes) Without(name string) Passes {
	at := p.index(name)
	if at < 0 {
		return append(slices.Clone(p), p.missing("without", name))
	}
	return slices.Concat(p[:at], p[at+1:])
}

// missing is a pass that fails the composition: it was to put a pass where (before, after, …) one named name it
// doesn't have.
func (p Passes) missing(where, name string) Pass {
	var names []string
	for _, pass := range p {
		names = append(names, pass.Name)
	}
	return Pass{Name: "missing " + name, Run: func(*Flow) error {
		return fmt.Errorf("the composition was to run a pass %s %q, which it doesn't have; its passes are %s", where, name,
			strings.Join(names, ", "))
	}}
}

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

// Flow is what passes share: the analysis they draw from, the graph they draw, the entry points and the metadata.
type Flow struct {
	*Analysis
	Options  Options
	Graph    *Graph
	Metadata map[string]any
	// entries are the entry points, in the order passes added them, and byID each by its ID.
	entries []*Entry
	byID    map[string]*Entry
	// drawn and folds are the Reach pass's decisions, which Capabilities follows.
	drawn map[*types.Func]bool
	folds map[*types.Func][]string
	// frameworks are the router libraries the routes are registered with.
	frameworks map[string]bool
	// root is the module directory evidence is relative to.
	root string
	// volatile are the data paths whose differences are expected variation (see Volatile).
	volatile []extractor.Volatile
}

// Volatile declares a data path of the extraction's items whose differences are expected variation, never a change,
// such as one of several equally good explanations (see extractor.Volatile).
func (f *Flow) Volatile(v extractor.Volatile) { f.volatile = append(f.volatile, v) }

// Evidence is the evidence for a position: its file relative to the module directory, or none outside it.
func (f *Flow) Evidence(file string, line int) []extractor.Evidence {
	if file == "" {
		return nil
	}
	relative, err := filepath.Rel(f.root, file)
	if err != nil || strings.HasPrefix(relative, "..") {
		return nil
	}
	return []extractor.Evidence{{Kind: "source", Source: filepath.ToSlash(relative), Location: &extractor.Location{Line: line}}}
}

// Component draws fn, in a boundary for its package, and returns its ID (`func:` and its full name).
func (f *Flow) Component(fn *types.Func, role string) string {
	core := f.f
	id := "func:" + fn.FullName()
	pkgID := "package:" + fn.Pkg().Path()
	f.Graph.Entity(&extractor.Entity{ID: pkgID, Kind: "package", Label: core.packageLabel(fn.Pkg()), Data: map[string]any{"importPath": fn.Pkg().Path()}})
	kind := role
	if kind == "" {
		kind = "function"
	}
	entity := &extractor.Entity{ID: id, Kind: kind, Label: shortName(fn), Data: map[string]any{"function": fn.FullName()}}
	if names := f.folds[fn]; len(names) > 0 {
		entity.Data["folds"] = names
	}
	if facts := core.funcs[fn]; facts != nil {
		entity.Evidence = f.Evidence(facts.file, facts.line)
	}
	f.Graph.Entity(entity)
	f.Graph.Relate("contains", pkgID, id, nil)
	return id
}

// drawEntry draws an entry point's entity.
func (f *Flow) drawEntry(entry *Entry) error {
	return Draw(f.Graph, Node[any]{ID: entry.ID, Kind: entry.Kind, Label: entry.Label, Data: entry.Data, Evidence: f.Evidence(entry.File, entry.Line)})
}

// roles are the roles entry points give functions: a handler's wins over any other.
func (f *Flow) roles() map[*types.Func]string {
	roles := map[*types.Func]string{}
	for _, entry := range f.entries {
		for _, step := range entry.Steps {
			if step.Func == nil {
				continue
			}
			// A handler's role wins over any other; between others, the first in byte order.
			current := roles[step.Func]
			if current == "" || step.Role == RoleHandler || current != RoleHandler && step.Role < current {
				roles[step.Func] = step.Role
			}
		}
	}
	return roles
}

// walkFolded visits start and, through calls, every function folded into it (not drawn), once each, depth first.
func (f *Flow) walkFolded(start *fnFacts, visit func(*fnFacts), drawnCallee func(*types.Func)) {
	core := f.f
	visited := map[*fnFacts]bool{}
	stack := []*fnFacts{start}
	for len(stack) > 0 {
		facts := stack[len(stack)-1]
		stack = stack[:len(stack)-1]
		if visited[facts] {
			continue
		}
		visited[facts] = true
		visit(facts)
		for _, callee := range core.callees(facts) {
			switch {
			case f.drawn[callee]:
				drawnCallee(callee)
			case core.funcs[callee] != nil:
				stack = append(stack, core.funcs[callee])
			}
		}
	}
}

// FlagChecks marks the module functions names name (as FunctionName spells them, or by full name) as flag checks, each
// its own provider: the pass inputs.flagChecks builds.
func FlagChecks(names ...string) Pass {
	return Pass{Name: PassFlagChecks, Run: func(flow *Flow) error {
		named := map[string]bool{}
		for _, name := range names {
			named[name] = true
		}
		for _, fn := range flow.f.order {
			if named[flagCheckName(fn, flow.Module())] || named[fn.FullName()] {
				flow.MarkFlagCheck(fn, displayName(fn))
			}
		}
		return nil
	}}
}

// Flags follows flag keys through the module's own wrappers (see Analysis.MarkFlagCheck).
func Flags() Pass {
	return Pass{Name: PassFlags, Run: func(flow *Flow) error {
		flow.f.propagateFlags()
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

// RouteGroups groups routes that share their leading path segments in a boundary (see groupRoutes).
func RouteGroups() Pass {
	return Pass{Name: PassRouteGroups, Run: func(flow *Flow) error {
		groupRoutes(flow.Graph, flow.entries)
		return nil
	}}
}
