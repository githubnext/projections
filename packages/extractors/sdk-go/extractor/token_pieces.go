package extractor

// The token estimator's pre-tokenizer, a port of packages/tokens/src/pieces.rs: splits text into the pieces the
// reference makes, each with the cost terms it reads.

type tokenPiece struct {
	text  string
	terms []tokenTerm
}

// split makes the pieces the reference pre-tokenizer makes (packages/tokens/src/pieces.rs).
func (e *tokenEstimator) split(text string) []tokenPiece {
	chars := []rune(text)
	classes := make([]int, len(chars))
	for i, c := range chars {
		classes[i] = e.classify(c)
	}
	var pieces []tokenPiece
	run := func(start int, belongs func(int) bool) int {
		end := start
		for end < len(classes) && belongs(classes[end]) {
			end++
		}
		return end
	}
	emit := func(start, end int, terms []tokenTerm) {
		kept := terms[:0]
		for _, t := range terms {
			if t.length > 0 {
				kept = append(kept, t)
			}
		}
		pieces = append(pieces, tokenPiece{string(chars[start:end]), kept})
	}
	runPiece := func(from, start int) int {
		c := classes[start]
		end := run(start, func(other int) bool { return other == c })
		breaksEnd := end
		if c == classPunct {
			breaksEnd = run(end, func(other int) bool { return other == classNewline })
		}
		emit(from, breaksEnd, []tokenTerm{{runTable(c), end - start}, {tableIndex("breaks"), breaksEnd - end}})
		return breaksEnd
	}
	word := func(from, start int, prefixed bool) int {
		isLower := func(c int) bool { return c == classLower || c >= classScript }
		uppersEnd := run(start, func(c int) bool { return c == classUpper })
		end := uppersEnd
		if uppersEnd < len(classes) && isLower(classes[uppersEnd]) {
			end = run(uppersEnd, isLower)
		}
		var terms []tokenTerm
		if prefixed {
			terms = append(terms, tokenTerm{tableIndex("prefix"), 1})
		}
		script := -1
		for _, c := range classes[start:end] {
			if c >= classScript && c-classScript > script {
				script = c - classScript
			}
		}
		switch {
		case e.common[string(chars[start:end])]:
			terms = append(terms, tokenTerm{tableIndex("common"), 1})
		case script >= 0:
			terms = append(terms, tokenTerm{len(fixedTables) + script, end - start})
		default:
			terms = append(terms, wordTerms(uppersEnd-start, end-uppersEnd)...)
		}
		emit(from, end, terms)
		return end
	}
	whitespace := func(start int) int {
		end := run(start, isWhitespace)
		for i := end - 1; i >= start; i-- {
			if classes[i] == classNewline {
				emit(start, i+1, []tokenTerm{{tableIndex("newlines"), i + 1 - start}})
				return i + 1
			}
		}
		last := end - 1
		if end >= len(classes) || !joins(classes[last], classes[end]) {
			emit(start, end, []tokenTerm{{tableIndex("spaces"), end - start}})
			return end
		}
		if last > start {
			emit(start, last, []tokenTerm{{tableIndex("spaces"), last - start}})
		}
		if isLetter(classes[end]) {
			return word(last, end, classes[last] == classBlank)
		}
		return runPiece(last, end)
	}
	for index := 0; index < len(classes); {
		c := classes[index]
		switch {
		case isWhitespace(c):
			index = whitespace(index)
		case isLetter(c):
			index = word(index, index, false)
		case c == classPunct && index+1 < len(classes) && isLetter(classes[index+1]):
			index = word(index, index+1, true)
		default:
			index = runPiece(index, index)
		}
	}
	return pieces
}
