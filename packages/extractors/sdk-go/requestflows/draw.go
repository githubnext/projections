package requestflows

// Route groups, and the names the extraction draws.

import (
	"go/types"
	"sort"
	"strings"

	"github.com/githubnext/projections/packages/extractors/sdk-go/extractor"
)

// groupRoutes draws each route in a boundary with the routes that share its leading path segments: the first segment,
// and the next while the segment is `api` or a version (`/api/v1/items`), so a large API folds into its resources. A
// prefix with only one route is a group too, so a group's identity never depends on how many routes it has: a change
// that adds a second route under a prefix adds only that route, never the group round the one already there.
func groupRoutes(g *Graph, entries []*Entry) {
	groups := map[string][]*Entry{}
	for _, entry := range entries {
		if entry.route == nil {
			continue
		}
		if prefix := groupPrefix(entry.route.path); prefix != "" {
			groups[prefix] = append(groups[prefix], entry)
		}
	}
	for prefix, members := range groups {
		id := "routes:" + prefix
		g.Entity(&extractor.Entity{ID: id, Kind: "module", Label: prefix, Data: map[string]any{"prefix": prefix}})
		for _, entry := range members {
			g.Relate("contains", id, entry.ID, nil)
		}
	}
}

// maxGroupSegments bounds how many leading segments name a route group.
const maxGroupSegments = 3

func groupPrefix(path string) string {
	if !strings.HasPrefix(path, "/") {
		return ""
	}
	segments := strings.Split(strings.Trim(path, "/"), "/")
	var kept []string
	for _, segment := range segments {
		if segment == "" || strings.ContainsAny(segment, "{}:*") || len(kept) == maxGroupSegments {
			break
		}
		kept = append(kept, segment)
		if !(segment == "api" || isVersion(segment)) {
			break
		}
	}
	// A path that is only its prefix (`/items` beside `/items/{id}`) belongs with it.
	if len(kept) == 0 {
		return ""
	}
	return "/" + strings.Join(kept, "/")
}

func isVersion(segment string) bool {
	return len(segment) > 1 && segment[0] == 'v' && isDigits(segment[1:])
}

// resolveSQL names the database generic SQL sinks reach: the one the module's drivers name, when they name one.
func (f *flows) resolveSQL() {
	if len(f.drivers) == 1 {
		for only := range f.drivers {
			f.sqlName = only
		}
	}
}

// system is what a sink reaches, its SQL database named (see resolveSQL).
func (f *flows) system(s *sink) string {
	if s.kind == sinkDatabase && s.system == sqlSystem && f.sqlName != "" {
		return f.sqlName
	}
	return s.system
}

// packageLabel names a package by its directory in the module, or its name for the module's own.
func (f *flows) packageLabel(pkg *types.Package) string {
	if f.program.Module != "" {
		if rest, ok := strings.CutPrefix(pkg.Path(), f.program.Module+"/"); ok {
			return rest
		}
		if pkg.Path() == f.program.Module {
			return pkg.Name()
		}
	}
	return pkg.Path()
}

// shortName names a function within its package: `listItems`, or `Handler.List` for a method.
func shortName(fn *types.Func) string {
	if name := receiverName(fn); name != "" {
		return name + "." + fn.Name()
	}
	return fn.Name()
}

func slug(text string) string {
	var b strings.Builder
	dash := false
	for _, r := range strings.ToLower(text) {
		if r >= 'a' && r <= 'z' || r >= '0' && r <= '9' || r == '.' {
			b.WriteRune(r)
			dash = false
		} else if !dash && b.Len() > 0 {
			b.WriteByte('-')
			dash = true
		}
	}
	return strings.TrimSuffix(b.String(), "-")
}

func sortedKeys[V any](m map[string]V) []string {
	out := make([]string, 0, len(m))
	for key := range m {
		out = append(out, key)
	}
	sort.Strings(out)
	return out
}

// ordered removes repeats, keeping the first of each: middleware runs in order.
func ordered(values []string) []string {
	seen := map[string]bool{}
	out := []string{}
	for _, value := range values {
		if !seen[value] {
			seen[value] = true
			out = append(out, value)
		}
	}
	return out
}
