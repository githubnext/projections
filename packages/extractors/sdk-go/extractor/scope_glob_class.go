package extractor

// A scope glob's class (packages/cli/src/runtime/scope.rs), as globset parses one: members and ranges, a leading ] or
// -, and ! or ^ negating it.

func (p *globParser) extend(span *[2]rune, end rune) {
	span[1] = end
	if end < span[0] {
		p.ok = false
	}
}

func (p *globParser) class() {
	var ranges [][2]rune
	negated := false
	if next := p.peek(); next == '!' || next == '^' {
		p.bump()
		negated = true
	}
	first, inRange := true, false
	for p.ok {
		character := p.bump()
		if character == none {
			p.ok = false
			return
		}
		switch {
		case character == ']' && !first:
			if inRange {
				ranges = append(ranges, [2]rune{'-', '-'})
			}
			p.push(globToken{kind: globClass, negated: negated, ranges: ranges})
			return
		case character == ']':
			ranges = append(ranges, [2]rune{']', ']'})
		case character == '-' && first:
			ranges = append(ranges, [2]rune{'-', '-'})
		case character == '-' && inRange:
			p.extend(&ranges[len(ranges)-1], '-')
			inRange = false
		case character == '-':
			inRange = true
		case inRange:
			p.extend(&ranges[len(ranges)-1], character)
			inRange = false
		default:
			ranges = append(ranges, [2]rune{character, character})
		}
		first = false
	}
}
