package requestflows

// Boundary reach: what kinds of boundary each entry point reaches through any chain of calls, as items a comparison
// matches, so "tool X now reaches Storage write" is a plain added relationship rather than something a consumer diffs
// out of two extractions. Opt-in: Default doesn't run it.

import (
	"fmt"
	"go/types"

	"github.com/githubnext/projections/packages/extractors/sdk-go/extractor"
)

// StageBoundaryReach is BoundaryReach's name. Put it after StageReach, which it reads the entry points' steps from.
const StageBoundaryReach = "go-request-flows/boundary-reach"

// Boundary is a kind of boundary: a system flows leave the module for (or a part of the module a convention treats as
// one) and whether reaching it writes.
type Boundary struct {
	System string `json:"system"`
	Write  bool   `json:"write"`
	// Category defaults to service for a convention's own systems. Neither it nor Icon changes identity.
	Category string `json:"category,omitempty"`
	Icon     string `json:"icon,omitempty"`
}

// boundaryCategory groups sinks by the kind of system reached, regardless of the client or access mode.
func boundaryCategory(kind string) string {
	switch kind {
	case sinkDatabase, sinkCache, sinkStorage:
		return kind
	case sinkHTTP:
		return "http"
	default:
		return "service"
	}
}

// ReachPath is the data of a `reaches` relationship: the first path that reaches its boundary, the functions from the
// entry point's step to Via, the one that crosses it.
type ReachPath struct {
	Via  string   `json:"via"`
	Path []string `json:"path"`
}

// Label is how the boundary is named: "Storage write", "GitHub call".
func (b Boundary) Label() string {
	if b.Write {
		return b.System + " write"
	}
	return b.System + " call"
}

// ID is the boundary entity's ID: `boundary:<system>:write` or `boundary:<system>:call`.
func (b Boundary) ID() string {
	if b.Write {
		return "boundary:" + slug(b.System) + ":write"
	}
	return "boundary:" + slug(b.System) + ":call"
}

// Verdict is what a call is, to boundary reach.
type Verdict int

const (
	// Follow is an ordinary call: followed into the callee, when the module declares it.
	Follow Verdict = iota
	// Cross is a call that crosses a boundary: the boundary is reached, and the callee isn't followed.
	Cross
	// Skip is plumbing (logging, metrics): neither a boundary nor followed.
	Skip
)

// caller names the function at the end of path, for an error.
func caller(path []string) string { return path[len(path)-1] }

// Classify says what a call from caller (a declared function, or nil for an entry point's literal) to callee (a module
// function, or the interface method an interface call names, before it resolves to the module types that implement
// it) is, and for Cross, which boundary it crosses. A convention declares its own systems and what writes here.
type Classify func(caller, callee *types.Func) (Verdict, Boundary)

// BoundaryReach draws, for each entry point, a `reaches` relationship to each kind of boundary it reaches through any
// chain of calls: the boundaries classify names, and the sinks the core recognizes (their system, a write when the
// call writes). Each relationship's data names the path that reaches it first (breadth first, callees by name):
// `via`, the function that crosses, and `path`, the functions from the entry point's step to it. Both are declared
// volatile, so more or fewer paths to a boundary already reached never count as a change; only the kinds an entry
// point reaches do. A nil classify follows every call.
func BoundaryReach(classify Classify) Stage {
	return BoundaryReachFor(func(*Entry) Classify { return classify })
}

// BoundaryReachFor is BoundaryReach with a classify for each entry point, for a convention whose calls depend on what
// the entry point is: a GET route skips the calls a handler makes only for PUT (see Facts.Calls and Branch). A nil
// classify for an entry point, or a nil classifyFor, follows every call.
func BoundaryReachFor(classifyFor func(entry *Entry) Classify) Stage {
	return Stage{Name: StageBoundaryReach, Run: func(cx *Context) error {
		core := cx.f
		for _, entry := range cx.entries {
			var classify Classify
			if classifyFor != nil {
				classify = classifyFor(entry)
			}
			type visit struct {
				facts *fnFacts
				path  []string
			}
			var queue []visit
			seen := map[*fnFacts]bool{}
			push := func(facts *fnFacts, path []string) {
				if facts != nil && !seen[facts] {
					seen[facts] = true
					queue = append(queue, visit{facts, path})
				}
			}
			for _, step := range entry.Steps {
				switch {
				case step.Func != nil && core.funcs[step.Func] != nil:
					push(core.funcs[step.Func], []string{displayName(step.Func)})
				case step.lit != nil:
					push(step.lit, []string{entry.Label})
				}
			}
			type crossing struct {
				boundary Boundary
				path     []string
			}
			reached := map[string]crossing{}
			reach := func(b Boundary, path []string) {
				if b.Category == "" {
					b.Category = "service"
				}
				id := b.ID()
				if _, ok := reached[id]; !ok {
					reached[id] = crossing{b, path}
				}
			}
			for len(queue) > 0 {
				current := queue[0]
				queue = queue[1:]
				for _, key := range sortedKeys(current.facts.sinks) {
					// Each access on its own: a function that reads and writes a sink reaches both. A client's other
					// calls (Prepare, Close) count only when it neither reads nor writes.
					access, sink := current.facts.access[key], core.sinks[key]
					system, category := core.system(sink), boundaryCategory(sink.kind)
					if access[accessWrites] {
						reach(Boundary{System: system, Write: true, Category: category}, current.path)
					}
					if access[accessReads] || access[accessCalls] && !access[accessWrites] {
						reach(Boundary{System: system, Category: category}, current.path)
					}
				}
				for _, callee := range core.called(current.facts) {
					verdict, boundary := Follow, Boundary{}
					if classify != nil {
						verdict, boundary = classify(current.facts.obj, callee)
					}
					switch verdict {
					case Cross:
						if boundary.System == "" {
							return fmt.Errorf("classify said the call from %s to %s crosses a boundary but named no system: return Follow or Skip, "+
								"or Cross with a Boundary that names its System", caller(current.path), callee.FullName())
						}
						reach(boundary, current.path)
					case Follow:
						for _, fn := range core.concrete(callee) {
							if facts := core.funcs[fn]; facts != nil && !seen[facts] {
								push(facts, append(append([]string{}, current.path...), displayName(fn)))
							}
						}
					}
				}
			}
			for _, id := range sortedKeys(reached) {
				b, path := reached[id].boundary, reached[id].path
				node := Node[Boundary]{ID: id, Kind: "boundary", Label: b.Label(), Data: b}
				if err := draw(cx.Graph, node); err != nil {
					return err
				}
				edge := Edge[ReachPath]{Kind: "reaches", From: entry.ID, To: id, Data: ReachPath{Via: path[len(path)-1], Path: path}}
				if err := Connect(cx.Graph, edge); err != nil {
					return err
				}
			}
		}
		cx.Volatile(extractor.Volatile{Collection: "relationships", Kinds: []string{"reaches"}, Path: "/data/via"})
		cx.Volatile(extractor.Volatile{Collection: "relationships", Kinds: []string{"reaches"}, Path: "/data/path"})
		return nil
	}}
}
