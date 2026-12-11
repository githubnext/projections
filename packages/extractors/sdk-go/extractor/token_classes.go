package extractor

// The token estimator's character classes and the decisions its pre-tokenizer makes from them, a port of
// packages/tokens/src/classes.rs and pieces.rs.

import "sort"

// asciiClass is the class of an ASCII character.
func asciiClass(c rune) int {
	switch {
	case c >= 'A' && c <= 'Z':
		return classUpper
	case c >= 'a' && c <= 'z':
		return classLower
	case c >= '0' && c <= '9':
		return classDigit
	case c == ' ':
		return classSpace
	case c == '\n' || c == '\r':
		return classNewline
	case c == '\t' || c == '\v' || c == '\f':
		return classBlank
	}
	return classPunct
}

// classify is a character's class: ASCII by its rules, anything else by the range holding it, else the `other` script.
func (e *tokenEstimator) classify(c rune) int {
	if c < 0x80 {
		return asciiClass(c)
	}
	code := int(c)
	i := sort.Search(len(e.ranges), func(i int) bool { return e.ranges[i].last >= code })
	if i < len(e.ranges) && e.ranges[i].first <= code {
		return e.ranges[i].class
	}
	return e.other
}

func isLetter(c int) bool     { return c == classUpper || c == classLower || c >= classScript }
func isWhitespace(c int) bool { return c == classSpace || c == classBlank || c == classNewline }

// joins says whether a blank joins the piece after it, as o200k's pattern joins it: a space joins a word,
// punctuation, CJK or emoji (digits take none), and any other blank, such as a tab, joins a word as its prefix.
func joins(blank, next int) bool {
	if blank == classSpace {
		return isLetter(next) || next == classPunct || next == classCJK || next == classEmoji
	}
	return blank == classBlank && isLetter(next)
}

func runTable(c int) int {
	switch c {
	case classDigit:
		return tableIndex("digits")
	case classCJK:
		return tableIndex("cjk")
	case classEmoji:
		return tableIndex("emoji")
	}
	return tableIndex("punct")
}

type tokenTerm struct{ table, length int }

// wordTerms costs a word's ASCII letters by its shape: lowercase, uppercase, capitalized, or an uppercase run before a
// capitalized word (`HTTPServer` costs as `HTTP` and `Server`).
func wordTerms(uppers, lowers int) []tokenTerm {
	switch {
	case uppers == 0:
		return []tokenTerm{{tableIndex("lower"), lowers}}
	case lowers == 0:
		return []tokenTerm{{tableIndex("upper"), uppers}}
	case uppers == 1:
		return []tokenTerm{{tableIndex("capitalized"), 1 + lowers}}
	}
	return []tokenTerm{{tableIndex("upper"), uppers - 1}, {tableIndex("capitalized"), 1 + lowers}}
}
