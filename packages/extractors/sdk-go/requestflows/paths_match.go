package requestflows

// What a path dispatcher's branches match: the segments, their alternatives and lengths, on top of the prefix and
// segments the callers matched, and the patterns that spells.

import (
	"go/token"
	"go/types"
	"slices"
	"sort"
	"strconv"
	"strings"
)

// pathBase is what a segments variable starts with: the prefix it was cut after and the segments its callers matched.
type pathBase struct {
	prefix    string
	segments  map[int]string
	inherited bool
}

// pathMatch is what a branch has matched on a segments variable, on top of its base.
type pathMatch struct {
	pathBase
	segments     map[int]string
	alternatives map[int][]string
	exact        int
	exactly      bool
	least        int
}

func (m pathMatch) merged() map[int]string {
	out := copySegments(m.pathBase.segments)
	for i, s := range m.segments {
		out[i] = s
	}
	return out
}

func copySegments(in map[int]string) map[int]string {
	out := make(map[int]string, len(in))
	for i, s := range in {
		out[i] = s
	}
	return out
}

func segmentsHead(segments map[int]string, n int) []string {
	out := make([]string, n)
	for i := range out {
		out[i] = pathPlaceholder
		if s, ok := segments[i]; ok {
			out[i] = s
		}
	}
	return out
}

func (m pathMatch) pattern() string {
	segments, n := m.merged(), m.exact
	if !m.exactly {
		for i := range segments {
			n = max(n, i+1)
		}
		n = max(n, m.least)
	}
	out := strings.TrimSuffix(m.prefix, "/")
	if n > 0 {
		out = m.prefix + strings.Join(segmentsHead(segments, n), "/")
	}
	if !m.exactly {
		out += pathOpen
	}
	return out
}

func (m pathMatch) patterns() []string {
	indexes := make([]int, 0, len(m.alternatives))
	for i := range m.alternatives {
		indexes = append(indexes, i)
	}
	if len(indexes) == 0 {
		return []string{m.pattern()}
	}
	at := slices.Min(indexes)
	out := make([]string, 0, len(m.alternatives[at]))
	for _, value := range m.alternatives[at] {
		alternative := m
		alternative.segments = m.merged()
		alternative.segments[at] = value
		out = append(out, alternative.pattern())
	}
	return out
}

// shifted are the bases a dispatcher handed segments[k:] starts with: one, or one for each value of an alternative
// segment the hand-off cuts off.
func (m pathMatch) shifted(k int) []pathBase {
	var out []pathBase
	for _, alternative := range m.cutAlternatives(k) {
		out = append(out, alternative.shiftedOnce(k))
	}
	return out
}

// cutAlternatives are m once for each value of its alternative segment below k, or m alone.
func (m pathMatch) cutAlternatives(k int) []pathMatch {
	for index, values := range m.alternatives {
		if index >= k {
			continue
		}
		out := make([]pathMatch, 0, len(values))
		for _, value := range values {
			alternative := m
			alternative.segments, alternative.alternatives = m.merged(), nil
			alternative.segments[index] = value
			out = append(out, alternative)
		}
		return out
	}
	return []pathMatch{m}
}

func (m pathMatch) shiftedOnce(k int) pathBase {
	segments := m.merged()
	out := pathBase{prefix: m.prefix, segments: map[int]string{}, inherited: true}
	if k > 0 {
		out.prefix += strings.Join(segmentsHead(segments, k), "/") + "/"
	}
	for i, s := range segments {
		if i >= k {
			out.segments[i-k] = s
		}
	}
	return out
}

// key spells a base: its prefix and the segments matched below it, by index.
func (b pathBase) key() string {
	var out strings.Builder
	out.WriteString(b.prefix)
	for _, i := range sortedInts(b.segments) {
		out.WriteString("|" + strconv.Itoa(i) + "=" + b.segments[i])
	}
	if b.inherited {
		out.WriteString("|inherited")
	}
	return out.String()
}
func sortedInts(in map[int]string) []int {
	out := make([]int, 0, len(in))
	for i := range in {
		out = append(out, i)
	}
	sort.Ints(out)
	return out
}

// readPath adds what a branch's own conditions match on variable to m, and reports whether they match segments.
func readPath(branch Branch, variable *types.Var, m pathMatch) (pathMatch, bool) {
	m.segments = copySegments(m.segments)
	found, length := false, false
	for _, condition := range branch.Conditions {
		if condition.Opaque || !slices.ContainsFunc(condition.Any, func(c Comparison) bool { return c.Subject.Root == variable }) {
			continue
		}
		if len(condition.Any) == 1 {
			c := condition.Any[0]
			switch {
			case c.Length:
				length = true
				m = m.bounded(c.Op, c.Value.Text)
			case c.Subject.Indexed && c.Op == token.EQL:
				m.segments[c.Subject.Index], found = c.Value.Text, true
			}
			continue
		}
		index, values, lengths := condition.Any[0].Subject.Index, []string{}, []int{}
		for _, c := range condition.Any {
			n, _ := strconv.Atoi(c.Value.Text)
			switch {
			case c.Subject.Root != variable || c.Op != token.EQL:
			case c.Length:
				lengths = append(lengths, n)
			case c.Subject.Indexed && c.Subject.Index == index:
				values = append(values, c.Value.Text)
			}
		}
		switch len(condition.Any) {
		case len(values):
			m.alternatives, found = map[int][]string{index: values}, true
		case len(lengths):
			m.least, length = max(m.least, slices.Min(lengths)), true
		}
	}
	return m, found || length && (m.inherited || len(m.merged()) > 0)
}

// bounded applies `len(segments) op n`.
func (m pathMatch) bounded(op token.Token, value string) pathMatch {
	n, err := strconv.Atoi(value)
	if err != nil {
		return m
	}
	switch op {
	case token.EQL:
		m.exact, m.exactly = n, true
	case token.GEQ:
		m.least = max(m.least, n)
	case token.GTR:
		m.least = max(m.least, n+1)
	}
	return m
}
