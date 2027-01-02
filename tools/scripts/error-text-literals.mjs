// For error-text-script.mjs: where a script's comments and literals end, and whether an expression starts where a
// `/` or `<` is.

/** The index of the newline ending the line `index` is on, or the source's end. */
export function lineEnd(source, index) {
  const end = source.indexOf('\n', index)
  return end < 0 ? source.length : end
}

/** The index after the block comment starting at `index`. */
export function blockEnd(source, index) {
  const end = source.indexOf('*/', index + 2)
  return end < 0 ? source.length : end + 2
}

/** The index after the string literal starting at `index` (its opening quote marked as code). */
export function quoted(source, index, code) {
  const quote = source[index]
  code[index] = 1
  let at = index + 1
  while (at < source.length && source[at] !== quote && source[at] !== '\n') at += source[at] === '\\' ? 2 : 1
  return at + 1
}

/** The index after the regular expression literal starting at `index`: its closing `/`, outside a class, and flags. */
export function regexEnd(source, index) {
  let at = index + 1
  let inClass = false
  while (at < source.length && source[at] !== '\n') {
    const character = source[at]
    if (character === '\\') at += 1
    else if (character === '[') inClass = true
    else if (character === ']') inClass = false
    else if (character === '/' && !inClass) break
    at += 1
  }
  at += 1
  while (at < source.length && /[a-z]/u.test(source[at])) at += 1
  return at
}

/** The keywords after which an expression starts, so a `/` opens a regular expression rather than dividing. */
const expressionKeywords = new Set([
  'return',
  'typeof',
  'case',
  'do',
  'else',
  'in',
  'of',
  'void',
  'yield',
  'await',
  'instanceof',
  'new',
  'delete',
  'throw',
])
/** The punctuation after which an expression starts. */
const expressionPunctuation = '(,=:[!&|?{};+-*%<>~^'
/** The word that ends at `last` in `source`, if one does. */
export function wordAt(source, last) {
  return /[\w$]+$/u.exec(source.slice(Math.max(0, last - 15), last + 1))?.[0]
}

/**
 * Whether an expression may start after the code at `last` (the last significant code, past whitespace and comments),
 * so a `/` there opens a regular expression and a `<` a JSX element: after a keyword or punctuation that ends none,
 * after a control-flow condition's `)` (`afterCondition`), or at the start.
 */
export function startsExpression(source, last, afterCondition) {
  if (last < 0) return true
  const character = source[last]
  if (character === ')') return afterCondition
  else if (/[\w$]/u.test(character)) return expressionKeywords.has(wordAt(source, last))
  else return expressionPunctuation.includes(character)
}
