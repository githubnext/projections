package requestflows

// Entry points: what a flow starts from. Routes are the built-in's; a convention adds its own (tools, events,
// commands, background loops) in a namespace of its own.

import (
	"fmt"
	"go/types"
	"regexp"
	"slices"
)

// The roles a step runs in: the kind of the function it runs when drawn, and the data of the entry point's call to it.
const (
	// RoleHandler is a function that handles the entry point.
	RoleHandler = "handler"
	// RoleMiddleware is a function that runs around the handler.
	RoleMiddleware = "middleware"
)

// Namespace is the ID prefix of a kind of item a convention adds (`tool` for `tool:connectors`), so its items never
// collide with the built-in's or another convention's. The built-in's own prefixes (Reserved) are refused.
type Namespace string

// Reserved are the ID prefixes the built-in's passes draw: `route:`, `routes:`, `func:`, `package:`, `sink:`, `flag:`
// and `boundary:`.
var Reserved = []Namespace{"route", "routes", "func", "package", "sink", "flag", "boundary"}

// namespaceSyntax is what a namespace may be spelled with: lowercase words joined by hyphens.
var namespaceSyntax = regexp.MustCompile(`^[a-z][a-z0-9]*(-[a-z0-9]+)*$`)

// Check says what is wrong with the namespace, if anything.
func (n Namespace) Check() error {
	if !namespaceSyntax.MatchString(string(n)) {
		return fmt.Errorf("namespace %q must be lowercase words joined by hyphens, such as tool or background-loop", string(n))
	}
	if slices.Contains(Reserved, n) {
		return fmt.Errorf("namespace %q is the built-in's own; name the convention's items in a namespace of their own", string(n))
	}
	return nil
}

// ID is the ID of key in the namespace: `tool:connectors`.
func (n Namespace) ID(key string) string { return string(n) + ":" + key }

// Step is one thing an entry point runs: a module function in a role.
type Step struct {
	Role string
	Func *types.Func
	// lit is a function literal the entry point runs instead (a route registered inline).
	lit *fnFacts
}

// Entry is an entry point: an entity the Reach pass draws calling the functions its steps run, and from which what it
// reaches is followed. Add one with Flow.AddEntry.
type Entry struct {
	ID, Kind, Label string
	// Data is the entry point's data: a struct (or a map) that encodes to a JSON object (see Node).
	Data any
	// File and Line, when File is set, are its evidence: a path relative to the module, or absolute.
	File  string
	Line  int
	Steps []Step
	// Reaches are the systems it reaches, set by the Reach pass.
	Reaches []string
	// route is the route it is, for one the Routes pass adds.
	route *route
	// core resolves what a step runs, for one AddEntry adds.
	core *flows
}

// Runs makes the entry point run fn as its handler.
func (e *Entry) Runs(fn *types.Func) { e.RunsAs(RoleHandler, fn) }

// RunsAs makes the entry point run fn in role, once: a generic function's declaration for an instantiation, and each
// module type's method that implements a module interface method, as a call through the interface runs.
func (e *Entry) RunsAs(role string, fn *types.Func) {
	fns := []*types.Func{fn.Origin()}
	if e.core != nil {
		fns = e.core.concrete(fn.Origin())
	}
	for _, fn := range fns {
		if !slices.ContainsFunc(e.Steps, func(step Step) bool { return step.Role == role && step.Func == fn }) {
			e.Steps = append(e.Steps, Step{Role: role, Func: fn})
		}
	}
}

// Entries are the entry points, in the order passes added them.
func (f *Flow) Entries() []*Entry { return slices.Clone(f.entries) }

// AddEntry adds the entry point key in namespace ns (ID `ns:key`, kind ns) with label and data, or returns the one
// already added with that ID, so passes can add an entry point from every fact that names it. It fails once the reach
// pass, which draws the entry points, has run.
func (f *Flow) AddEntry(ns Namespace, key, label string, data any) (*Entry, error) {
	if err := ns.Check(); err != nil {
		return nil, err
	}
	if f.drawn != nil {
		return nil, fmt.Errorf("entry point %s was added after the reach pass, which draws them: put the pass that adds it before requestflows.PassReach", ns.ID(key))
	}
	if key == "" {
		return nil, fmt.Errorf("an entry point in namespace %s needs a key", ns)
	}
	if found := f.byID[ns.ID(key)]; found != nil {
		return found, nil
	}
	entry := &Entry{ID: ns.ID(key), Kind: string(ns), Label: label, Data: data, core: f.f}
	f.add(entry)
	return entry, nil
}

// add adds entry, which no other entry point has the ID of.
func (f *Flow) add(entry *Entry) {
	if f.byID == nil {
		f.byID = map[string]*Entry{}
	}
	f.byID[entry.ID] = entry
	f.entries = append(f.entries, entry)
}
