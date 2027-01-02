package extractor

import "unicode/utf8"

// How deep the runner's matcher nests a scope glob's regular expression (packages/extractors/sdk/src/runner_globs.rs),
// for scope_glob_parse.go. regex-syntax, its parser, counts a level for each group, alternation, sequence of more than
// one item, repetition and bracketed class, and for a class's union of more than one member.

// maxExpressionNesting is the deepest a glob's regular expression may nest: regex-syntax's limit, which globset's regex
// compiler keeps. A sequence, class or star inside alternatives nests a level more, so a glob within maxAlternatesDepth
// can still nest past it ({a{a{…},b},b} does at 84 groups).
const maxExpressionNesting = 250

// globWritten is what the runner's matcher writes for a token in its regular expression: how many items it adds to the
// sequence it's in, and how deep the deepest of them nests.
type globWritten struct {
	items, nesting int
}

// fixedWritten is what the runner's matcher writes for each token whose writing is fixed: ? is [^/], * is [^/]*, **/ is
// (?:/?|.*/), /**/ is (?:/|/.*/) and a trailing /** is / then .*.
var fixedWritten = map[globKind]globWritten{
	globAny:                 {1, 1},
	globZeroOrMore:          {1, 2},
	globRecursivePrefix:     {1, 4},
	globRecursiveZeroOrMore: {1, 4},
	globRecursiveSuffix:     {2, 1},
}

// written is what the runner's matcher writes for token: a literal is its UTF-8 bytes; a class is bracketed, and a union
// of its members' bytes when more than one (a range writes its start's bytes and its end's, the last of one and the
// first of the other a range); and alternatives are what their parser noted as it closed them.
func (token globToken) written() globWritten {
	switch token.kind {
	case globLiteral:
		return globWritten{utf8.RuneLen(token.character), 0}
	case globClass:
		members := 0
		for _, span := range token.ranges {
			if span[0] == span[1] {
				members += utf8.RuneLen(span[0])
			} else {
				members += utf8.RuneLen(span[0]) + utf8.RuneLen(span[1]) - 1
			}
		}
		if members == 1 {
			return globWritten{1, 1}
		}
		return globWritten{1, 2}
	case globAlternates:
		return token.expression
	default:
		return fixedWritten[token.kind]
	}
}

// sequenceNesting is how deep tokens nest as the runner's matcher writes them in a sequence, a level more when that
// holds more than one item; false when they write nothing.
func sequenceNesting(tokens []globToken) (int, bool) {
	items, nesting := 0, 0
	for _, token := range tokens {
		each := token.written()
		items += each.items
		nesting = max(nesting, each.nesting)
	}
	switch {
	case items == 0:
		return 0, false
	case items == 1:
		return nesting, true
	default:
		return nesting + 1, true
	}
}

// alternatesWritten is what the runner's matcher writes for alternatives of branches: nothing when no branch writes
// anything, else a group, holding an alternation of those that do when more than one does.
func alternatesWritten(branches [][]globToken) globWritten {
	parts, deepest := 0, 0
	for _, branch := range branches {
		if nesting, writes := sequenceNesting(branch); writes {
			parts++
			deepest = max(deepest, nesting)
		}
	}
	switch parts {
	case 0:
		return globWritten{}
	case 1:
		return globWritten{1, deepest + 1}
	default:
		return globWritten{1, deepest + 2}
	}
}

// nestsTooDeep is whether the runner's matcher's regular expression for tokens, the sequence (?-u)^…$, nests deeper
// than its parser takes.
func nestsTooDeep(tokens []globToken) bool {
	deepest := 0
	for _, token := range tokens {
		deepest = max(deepest, token.written().nesting)
	}
	return 1+deepest > maxExpressionNesting
}
