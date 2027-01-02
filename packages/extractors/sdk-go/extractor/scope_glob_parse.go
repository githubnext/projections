package extractor

// The runner's scope globs as globset parses them (packages/cli/src/runtime/scope.rs), for scope_glob.go.

type globKind int

const (
	globLiteral globKind = iota
	globAny
	globZeroOrMore
	globRecursivePrefix
	globRecursiveSuffix
	globRecursiveZeroOrMore
	globClass
	globAlternates
)

// maxAlternatesDepth is the deepest that alternatives may nest: the runner's matcher holds globset 0.4.22's limit,
// which refuses a glob whose groups nest 101 deep. Every group counts, even one whose branches write nothing ({}, {,}).
const maxAlternatesDepth = 100

type globToken struct {
	kind      globKind
	character rune
	negated   bool
	ranges    [][2]rune
	branches  [][]globToken
	// expression is what the runner's matcher writes for alternatives, noted as the parser closes them.
	expression globWritten
}

// globParser parses a glob as globset does; ok turns false for one it doesn't compile, which then matches nothing.
type globParser struct {
	characters        []rune
	index             int
	previous, current rune
	done              bool
	branches          [][]globToken
	alternates        []int
	ok                bool
}

// none is the rune bump and peek give past the glob's end; a glob's own runes are never it.
const none rune = -1

func (p *globParser) bump() rune {
	p.previous = p.current
	p.current = p.peek()
	p.index++
	return p.current
}

func (p *globParser) peek() rune {
	if p.index < len(p.characters) {
		return p.characters[p.index]
	}
	return none
}

func (p *globParser) push(token globToken) {
	p.branches[len(p.branches)-1] = append(p.branches[len(p.branches)-1], token)
}

func (p *globParser) pair() {
	p.push(globToken{kind: globZeroOrMore})
	p.push(globToken{kind: globZeroOrMore})
}

func (p *globParser) star() {
	before := p.previous
	if p.peek() != '*' {
		p.push(globToken{kind: globZeroOrMore})
		return
	}
	p.bump()
	if len(p.branches[len(p.branches)-1]) == 0 {
		if next := p.peek(); next != none && next != '/' {
			p.pair()
		} else {
			p.push(globToken{kind: globRecursivePrefix})
			p.bump()
		}
		return
	}
	if before != '/' && (len(p.branches) <= 1 || before != ',' && before != '{') {
		p.pair()
		return
	}
	var suffix bool
	switch next := p.peek(); {
	case next == none:
		p.bump()
		suffix = true
	case (next == ',' || next == '}') && len(p.branches) >= 2:
		suffix = true
	case next == '/':
		p.bump()
	default:
		p.pair()
		return
	}
	branch := p.branches[len(p.branches)-1]
	popped := branch[len(branch)-1]
	p.branches[len(p.branches)-1] = branch[:len(branch)-1]
	switch {
	case popped.kind == globRecursivePrefix || popped.kind == globRecursiveSuffix:
		p.push(popped)
	case suffix:
		p.push(globToken{kind: globRecursiveSuffix})
	default:
		p.push(globToken{kind: globRecursiveZeroOrMore})
	}
}

func (p *globParser) parse() []globToken {
	for character := p.bump(); p.ok && character != none; character = p.bump() {
		switch {
		case character == '?':
			p.push(globToken{kind: globAny})
		case character == '*':
			p.star()
		case character == '[':
			p.class()
		case character == '{':
			// Past maxAlternatesDepth groups, every one counted, the runner's matcher doesn't compile the glob.
			if len(p.alternates) >= maxAlternatesDepth {
				p.ok = false
				break
			}
			p.alternates = append(p.alternates, len(p.branches))
			p.branches = append(p.branches, nil)
		case character == '}':
			if len(p.alternates) == 0 {
				p.ok = false
				break
			}
			start := p.alternates[len(p.alternates)-1]
			p.alternates = p.alternates[:len(p.alternates)-1]
			branches := append([][]globToken(nil), p.branches[start:]...)
			p.branches = p.branches[:start]
			p.push(globToken{kind: globAlternates, branches: branches, expression: alternatesWritten(branches)})
		case character == ',' && len(p.alternates) > 0:
			p.branches = append(p.branches, nil)
		case character == '\\':
			escaped := p.bump()
			if escaped == none {
				p.ok = false
				break
			}
			p.push(globToken{kind: globLiteral, character: escaped})
		default:
			p.push(globToken{kind: globLiteral, character: character})
		}
	}
	if !p.ok || len(p.branches) > 1 || nestsTooDeep(p.branches[0]) {
		p.ok = false
		return nil
	}
	return p.branches[0]
}
