// The token estimator's pre-tokenizer, a port of packages/tokens/src/pieces.rs: splits text into the pieces the
// reference makes, each with the cost terms it reads.
import {
  FIXED_TABLES,
  type CharClass,
  type Lexicon,
  type Term,
  at,
  classify,
  isLetter,
  isWhitespace,
  joins,
  runTable,
  tableIndex,
  wordTerms,
} from './token-classes.ts'

/** One piece of text and the cost terms it reads. */
export interface Piece {
  text: string
  terms: Term[]
}

const isLower = (c: CharClass | undefined) => c === 'lower' || typeof c === 'number'

/** Splits text into the pieces the reference pre-tokenizer makes (packages/tokens/src/pieces.rs). */
export function split(text: string, table: Lexicon): Piece[] {
  const chars = Array.from(text)
  const classes = chars.map(c => classify(c, table))
  const pieces: Piece[] = []
  const run = (start: number, belongs: (c: CharClass) => boolean) => {
    let end = start
    while (end < classes.length && belongs(at(classes, end))) end++
    return end
  }
  const emit = (start: number, end: number, terms: Term[]) => {
    pieces.push({text: chars.slice(start, end).join(''), terms: terms.filter(([, length]) => length > 0)})
  }
  const runPiece = (from: number, start: number) => {
    const c = at(classes, start)
    const end = run(start, other => other === c)
    const breaksEnd = c === 'punct' ? run(end, other => other === 'newline') : end
    emit(from, breaksEnd, [
      [runTable(c), end - start],
      [tableIndex('breaks'), breaksEnd - end],
    ])
    return breaksEnd
  }
  const word = (from: number, start: number, prefixed: boolean) => {
    const uppersEnd = run(start, c => c === 'upper')
    const end = isLower(classes[uppersEnd]) ? run(uppersEnd, isLower) : uppersEnd
    const terms: Term[] = prefixed ? [[tableIndex('prefix'), 1]] : []
    // The script `scripts` lists last among the word's letters; a loop, since a long word is too many arguments to spread.
    const script = classes.slice(start, end).reduce<number>((last, c) => (typeof c === 'number' && c > last ? c : last), -1)
    if (table.common.has(chars.slice(start, end).join(''))) terms.push([tableIndex('common'), 1])
    else if (script >= 0) terms.push([FIXED_TABLES.length + script, end - start])
    else terms.push(...wordTerms(uppersEnd - start, end - uppersEnd))
    emit(from, end, terms)
    return end
  }
  const whitespace = (start: number) => {
    const end = run(start, isWhitespace)
    const lastBreak = classes.slice(start, end).lastIndexOf('newline')
    if (lastBreak >= 0) {
      emit(start, start + lastBreak + 1, [[tableIndex('newlines'), lastBreak + 1]])
      return start + lastBreak + 1
    }
    const last = end - 1
    const blank = at(classes, last)
    const next = classes[end]
    if (next === undefined || !joins(blank, next)) {
      emit(start, end, [[tableIndex('spaces'), end - start]])
      return end
    }
    if (last > start) emit(start, last, [[tableIndex('spaces'), last - start]])
    return isLetter(next) ? word(last, end, blank === 'blank') : runPiece(last, end)
  }
  let index = 0
  while (index < classes.length) {
    const c = at(classes, index)
    if (isWhitespace(c)) index = whitespace(index)
    else if (isLetter(c)) index = word(index, index, false)
    else if (c === 'punct' && isLetter(classes[index + 1])) index = word(index, index + 1, true)
    else index = runPiece(index, index)
  }
  return pieces
}
