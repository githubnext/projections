// Swift source as code for the built-ins check (languages/swift.mjs): its comments and literals blanked out (lengths and
// newlines kept), and what a file declares, imports and runs as tests, from text, without a toolchain.
import {functionAt} from './bodies.mjs'

/** Spaces for `text`, its newlines kept: what a comment or a literal's text leaves of itself in code. */
const blank = text => text.replaceAll(/[^\n]/gu, ' ')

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
 * The delimiter of the string literal at `at`, if one starts there: `"`, `"""`, or either after `#`s (a raw string,
 * which ends with as many). Its `hashes` count.
 */
function literalAt(source, at) {
  let hashes = 0
  while (source[at + hashes] === '#') hashes++
  if (source[at + hashes] !== '"') return undefined
  const quotes = source.startsWith('"""', at + hashes) ? '"""' : '"'
  return {open: '#'.repeat(hashes) + quotes, close: quotes + '#'.repeat(hashes), hashes}
}

/** The index just past the literal opening at `at` with `literal`'s delimiters. An escape never closes one. */
function literalEnd(source, at, literal) {
  const escape = `\\${'#'.repeat(literal.hashes)}`
  for (let index = at + literal.open.length; index < source.length; index++) {
    if (source.startsWith(escape, index)) index += escape.length
    else if (source.startsWith(literal.close, index)) return index + literal.close.length
    else if (!literal.close.startsWith('"""') && source[index] === '\n') return index + 1
  }
  return source.length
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
      const inner = Math.max(at + literal.open.length, end - literal.close.length)
      code += literal.open + blank(source.slice(at + literal.open.length, inner)) + source.slice(inner, end)
      at = end
    } else {
      code += source[at]
      at++
    }
  }
  return code
}

/** The modules `code` imports: `{module, testable}`, a declaration on a line of its own. */
export const swiftImports = code =>
  [...code.matchAll(/^\s*(@testable\s+)?import\s+(?:(?:typealias|struct|class|enum|protocol|let|var|func)\s+)?(\w+)/gmu)].map(
    ([, testable, module]) => ({module, testable: Boolean(testable)}),
  )

/** The functions `code` declares: `{name, body, text, attributes}`, the attributes written before `func`. */
export function swiftFunctions(code) {
  return [
    ...code.matchAll(
      /((?:@[\w.]+(?:\([^)]*\))?\s+)*)(?:(?:public|internal|private|fileprivate|static|final|override|mutating)\s+)*func\s+(\w+)/gu,
    ),
  ].map(match => ({...functionAt(code, match, match[2], match.index + match[0].length), attributes: match[1]}))
}

/** The test cases among `functions`: Swift Testing's `@Test`, not disabled. */
export const swiftTestCases = functions =>
  functions.filter(({attributes}) => /@Test\b/u.test(attributes) && !/@Test\s*\([^)]*\.disabled\b/u.test(attributes))

/** The types `code` declares, by name. */
export const swiftTypes = code => [...code.matchAll(/\b(?:struct|class|enum|actor|protocol)\s+(\w+)/gu)].map(([, name]) => name)

/** Whether `text`, a function's signature and body, declares `name` itself: a parameter or a local of that name. */
export const swiftShadows = (text, name) => new RegExp(`\\b(?:let|var)\\s+${name}\\b|[(,]\\s*(?:\\w+\\s+)?${name}\\s*:`, 'u').test(text)

/** Whether `code` is a program: `@main`, or top-level code in a `main.swift`. */
export const swiftProgram = (file, code) => file.endsWith('/main.swift') || /(?:^|\s)@main\b/u.test(code)
