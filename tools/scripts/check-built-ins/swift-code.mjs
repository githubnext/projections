// Swift source as code for the built-ins check (languages/swift.mjs): its comments and literals blanked out (lengths and
// newlines kept), and what a file declares, imports and runs as tests, from text, without a toolchain.
import {closing, functionAt} from './bodies.mjs'

/** Spaces for `text`, its newlines and length in UTF-16 code units kept: what a comment or a literal's text leaves of itself in code. */
const blank = text => text.replaceAll(/[^\n]/gu, character => ' '.repeat(character.length))

/** The index just past the block comment opening at `at`: Swift's nest. */
function commentEnd(source, at) {
  let depth = 0
  for (let index = at; index < source.length - 1; index++) {
    if (source.startsWith('/*', index)) {
      depth++
      index++
    } else if (source.startsWith('*/', index)) {
      depth--
      index++
      if (depth === 0) return index + 1
    }
  }
  return source.length
}

/**
 * The delimiter of the string or extended regex literal at `at`, if one starts there: `"`, `"""`, or a hash-delimited string or regex,
 * which ends with as many hashes. Its `hashes` count.
 */
function literalAt(source, at) {
  let hashes = 0
  while (source[at + hashes] === '#') hashes++
  if (hashes && source[at + hashes] === '/') return {open: `${'#'.repeat(hashes)}/`, close: `/${'#'.repeat(hashes)}`, hashes}
  if (source[at + hashes] !== '"') return undefined
  const quotes = source.startsWith('"""', at + hashes) ? '"""' : '"'
  return {open: '#'.repeat(hashes) + quotes, close: quotes + '#'.repeat(hashes), hashes}
}

/** The escape that starts an escape sequence or an interpolation in `literal`: `\\`, after as many `#`s as it has. */
const escapeOf = literal => `\\${'#'.repeat(literal.hashes)}`

/** The index just past the literal opening at `at` with `literal`'s delimiters. An escape never closes one, nor does
 * what an interpolation holds. */
function literalEnd(source, at, literal) {
  const escape = escapeOf(literal)
  for (let index = at + literal.open.length; index < source.length;) {
    if (source.startsWith(escape, index)) {
      index += escape.length
      index = source[index] === '(' ? interpolationEnd(source, index) : index + 1
    } else if (source.startsWith(literal.close, index)) return index + literal.close.length
    else if (literal.close.startsWith('"') && !literal.close.startsWith('"""') && source[index] === '\n') return index + 1
    else index++
  }
  return source.length
}

/** The index just past the interpolation whose `(` is at `at`: its parentheses balanced, its own literals and comments skipped. */
function interpolationEnd(source, at) {
  let depth = 0
  for (let index = at; index < source.length;) {
    const literal = literalAt(source, index)
    if (literal) {
      index = literalEnd(source, index, literal)
      continue
    }
    if (source.startsWith('//', index)) {
      const end = source.indexOf('\n', index)
      index = end < 0 ? source.length : end
      continue
    }
    if (source.startsWith('/*', index)) {
      index = commentEnd(source, index)
      continue
    }
    if (source[index] === '(') depth++
    else if (source[index] === ')' && --depth === 0) return index + 1
    index++
  }
  return source.length
}

/** The literal opening at `at` and ending at `end` as code: its delimiters and its interpolations' expressions kept,
 * the rest of its text blanked. */
function literalCode(source, at, literal, end) {
  const escape = escapeOf(literal)
  const inner = Math.max(at + literal.open.length, end - literal.close.length)
  let code = literal.open
  let text = at + literal.open.length
  for (let index = text; index < inner;) {
    if (source.startsWith(escape, index) && source[index + escape.length] === '(') {
      const open = index + escape.length
      const stop = Math.min(interpolationEnd(source, open), inner)
      code += blank(source.slice(text, open)) + swiftCode(source.slice(open, stop))
      index = stop
      text = stop
    } else index += source.startsWith(escape, index) ? escape.length + 1 : 1
  }
  return code + blank(source.slice(text, inner)) + source.slice(inner, end)
}

/** `source` with its comments and literals' text blanked out: a literal keeps its delimiters, so it is still one. */
export function swiftCode(source) {
  let code = ''
  let at = 0
  while (at < source.length) {
    const literal = literalAt(source, at)
    if (source.startsWith('//', at)) {
      const end = source.indexOf('\n', at)
      const stop = end < 0 ? source.length : end
      code += blank(source.slice(at, stop))
      at = stop
    } else if (source.startsWith('/*', at)) {
      const stop = commentEnd(source, at)
      code += blank(source.slice(at, stop))
      at = stop
    } else if (literal) {
      const end = literalEnd(source, at, literal)
      code += literalCode(source, at, literal, end)
      at = end
    } else {
      code += source[at]
      at++
    }
  }
  return code
}

/** An attribute's arguments, `(…)`, with parentheses nested three deep in them, as Swift Testing's traits are (`@Test(.tags(.integration))`). */
const ARGUMENTS = String.raw`\((?:[^()]|\((?:[^()]|\([^()]*\))*\))*\)`

/** An attribute and its arguments, if any. */
const ATTRIBUTE = String.raw`@[\w.]+(?:${ARGUMENTS})?`

/** The modules `code` imports: `{module, testable}`, a declaration on a line of its own, after any attributes (`@testable`, `@preconcurrency`) and access level. */
export const swiftImports = code =>
  [
    ...code.matchAll(
      new RegExp(
        String.raw`(?:^|;)\s*((?:${ATTRIBUTE}\s+|(?:public|package|internal|fileprivate|private)\s+)*)import\s+(?:(?:typealias|struct|class|enum|protocol|let|var|func)\s+)?(\w+)`,
        'gmu',
      ),
    ),
  ].map(([, prefix, module]) => ({module, testable: /@testable\b/u.test(prefix)}))

/** The functions `code` declares: `{name, body, text, start, attributes}`, the attributes written before `func`. */
export function swiftFunctions(code) {
  const disabled = disabledSuites(code)
  return [
    ...code.matchAll(
      new RegExp(
        String.raw`((?:${ATTRIBUTE}\s+)*)(?:(?:public|internal|private|fileprivate|static|final|override|mutating)\s+)*func\s+(\w+)`,
        'gu',
      ),
    ),
  ].map(match => ({
    ...functionAt(code, match, match[2], match.index + match[0].length),
    start: match.index,
    attributes: match[1],
    inDisabledSuite: disabled.some(([start, end]) => match.index > start && match.index < end),
  }))
}

/**
 * Whether the condition trait `.<kind>` at `at` in `traits` may keep a test from running. Only a literal
 * `.disabled(if: false)` or `.enabled(if: true)` never does: an unconditional `.disabled`, any other condition (an
 * expression or a closure) and `.enabled(if: false)` may, so a test so marked is no evidence that it runs.
 */
function mayStop(traits, kind, at) {
  let end = at
  while (/\s/u.test(traits[end] ?? '')) end++
  const call = traits[end] === '(' ? traits.slice(end, closing(traits, end)) : ''
  end += call.length
  while (/\s/u.test(traits[end] ?? '')) end++
  if (traits[end] === '{') return true
  const condition = /^\(\s*if\s*:\s*(\w+)\s*[,)]/u.exec(call)?.[1]
  return condition !== (kind === 'enabled' ? 'true' : 'false')
}

/** Whether `attributes` hold `attribute` (`@Test`, `@Suite`) with a condition trait that may keep its tests from running. */
const disables = (attributes, attribute) => {
  const traits = new RegExp(String.raw`${attribute}\b\s*(${ARGUMENTS})?`, 'u').exec(attributes)?.[1] ?? ''
  return [...traits.matchAll(/\.(enabled|disabled)\b/gu)].some(match => mayStop(traits, match[1], match.index + match[0].length))
}

/** The `[start, end)` of the body of each type `code` declares as a suite a condition trait may disable (`@Suite(.disabled(…))`), whose tests, nested suites' too, may never run. */
function disabledSuites(code) {
  const types = new RegExp(
    String.raw`((?:${ATTRIBUTE}\s+)*)(?:(?:public|internal|private|fileprivate|final)\s+)*(?:struct|class|enum|actor)\s+\w[^{]*\{`,
    'gu',
  )
  return [...code.matchAll(types)]
    .filter(([, attributes]) => disables(attributes, '@Suite'))
    .map(match => {
      const open = match.index + match[0].length - 1
      return [open, closing(code, open)]
    })
}

/** The test cases among `functions`: Swift Testing's `@Test`, run whatever the conditions: neither it nor a suite it's in may be disabled. */
export const swiftTestCases = functions =>
  functions.filter(({attributes, inDisabledSuite}) => /@Test\b/u.test(attributes) && !disables(attributes, '@Test') && !inDisabledSuite)

/** Whether `text`, a function's signature and body, declares `name` itself: a parameter or a local of that name. */
export const swiftShadows = (text, name) => new RegExp(`\\b(?:let|var)\\s+${name}\\b|[(,]\\s*(?:\\w+\\s+)?${name}\\s*:`, 'u').test(text)

/** Whether `code` is a program: `@main`, or top-level code in a `main.swift`. */
export const swiftProgram = (file, code) => file.endsWith('/main.swift') || /(?:^|\s)@main\b/u.test(code)
