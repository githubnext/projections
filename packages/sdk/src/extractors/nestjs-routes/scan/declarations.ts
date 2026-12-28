// What a module declares at its top level that a path may be built from: its `const` declarations, its enums and its
// exports (an exported `let`, `var`, function, class or namespace too, whose value is never read). Values are kept as
// written, for the values reader; nothing is evaluated.
import {is, isWord, type Token} from '../lexer.ts'
import {closing, writtenTokens} from '../syntax.ts'
import {member} from './decorators.ts'
import {annotationEnd, declaratorEnd, valueEnds} from './ends.ts'
import {boundNames, enumeration, exports} from './modules.ts'
import type {Constant, Enum, Export} from './types.ts'

/** What `declarations` finds. */
export interface Declarations {
  readonly constants: Constant[]
  readonly enums: Enum[]
  readonly exports: Export[]
}

/** Modifiers between `export` and the keyword of what it exports. */
const EXPORT_MODIFIERS = ['declare', 'const', 'async', 'abstract']

/** The keywords of exported declarations whose value is never read, but whose name the module exports. */
const NAMED = ['function', 'class', 'namespace', 'module']

/**
 * The `const` declarations, enums and exports at the top level of `tokens`: inside no bracket, so a function's or a
 * class's own are never read.
 */
export function declarations(tokens: readonly Token[]): Declarations {
  const found: Declarations = {constants: [], enums: [], exports: []}
  let at = 0
  while (at < tokens.length) {
    const next = declarationAt(tokens, at, found)
    const close = closing(tokens, at)
    if (next !== undefined) at = Math.max(next, at + 1)
    else if (close !== undefined) at = close + 1
    else at++
  }
  return found
}

/** Reads the declaration at `at` into `found`, if there is one there, returning where reading stopped. */
function declarationAt(tokens: readonly Token[], at: number, found: Declarations): number | undefined {
  const token = tokens[at]!
  // `const` in an assertion (`'a' as const`) or a type parameter (`<const T>`) declares nothing.
  const modifier = at > 0 && (isWord(tokens[at - 1], 'as') || is(tokens[at - 1], '<') || is(tokens[at - 1], ','))
  if (member(tokens, at) || (modifier && isWord(token, 'const'))) return undefined
  else if (isWord(token, 'const') && !isWord(tokens[at + 1], 'enum')) return constants(tokens, at + 1, exported(tokens, at), found.constants)
  else if ((isWord(token, 'let') || isWord(token, 'var')) && exported(tokens, at)) {
    // Its value may change, so it's never read, but it's still what the module exports by that name.
    const first = found.constants.length
    const next = constants(tokens, at + 1, true, found.constants)
    for (const declared of found.constants.slice(first)) declared.value = undefined
    return next
  } else if (NAMED.some(word => isWord(token, word)) && exported(tokens, at)) {
    // A generator's `*` comes before its name.
    const name = tokens[is(tokens[at + 1], '*') ? at + 2 : at + 1]
    if (name?.kind === 'ident') found.constants.push({name: name.text, value: undefined, exported: true, line: name.line})
    return undefined
  } else if (isWord(token, 'enum')) return enumeration(tokens, at, exported(tokens, at), found.enums)
  else if (isWord(token, 'export')) return exports(tokens, at, found.exports)
  else return undefined
}

/**
 * Whether the declaration whose keyword is at `at` (`const`, `enum`, `let`, `function`, `namespace`, `module`...) is
 * exported: `export` before it, past `declare`, a `const enum`'s `const`, an `async` function's `async` and an
 * `abstract` class's `abstract`.
 */
function exported(tokens: readonly Token[], at: number): boolean {
  let before = at
  while (before > 0 && EXPORT_MODIFIERS.some(modifier => isWord(tokens[before - 1], modifier))) before--
  return before > 0 && isWord(tokens[before - 1], 'export')
}

/**
 * The end of the value at `at` that the values reader may read (a string, a template literal, or a name or member such
 * as `ApiPath.Rest`), past an `as` type assertion (`'api' as const`), with the end of what it keeps; `undefined` for any
 * other expression.
 */
function operand(tokens: readonly Token[], at: number): [number, number] | undefined {
  const first = tokens[at]
  if (!first) return undefined
  let end = at + 1
  if (first.kind === 'ident') {
    while (is(tokens[end], '.') && tokens[end + 1]?.kind === 'ident') end += 2
  } else if (first.kind !== 'str' && first.kind !== 'template') return undefined
  const kept = end
  if (isWord(tokens[end], 'as') && tokens[end + 1]?.kind === 'ident') end += 2
  return [kept, end]
}

/**
 * The declarators of the `const` declaration whose first name is at `at`, each with its value as written when it is one
 * `operand` reads (`exported` when the declaration is), added to `found`; returns where reading stopped. A destructuring
 * pattern's names are declared without a value read.
 */
function constants(tokens: readonly Token[], from: number, isExported: boolean, found: Constant[]): number {
  let at = from
  for (;;) {
    const first = tokens[at]
    if (!first) return at
    let names: Token[]
    const close = is(first, '{') || is(first, '[') ? closing(tokens, at) : undefined
    if (first.kind === 'ident') {
      names = [first]
      at++
    } else if (close !== undefined) {
      names = boundNames(tokens.slice(at + 1, close))
      at = close + 1
    } else return at
    if (is(tokens[at], ':')) at = annotationEnd(tokens, at + 1)
    let value: string | undefined
    if (is(tokens[at], '=')) {
      at++
      const read = operand(tokens, at)
      if (read && valueEnds(tokens, read[1]) && first.kind === 'ident') {
        value = writtenTokens(tokens.slice(at, read[0]))
        at = read[1]
      } else at = declaratorEnd(tokens, at)
    }
    for (const name of names) found.push({name: name.text, value, exported: isExported, line: name.line})
    if (!is(tokens[at], ',')) return at
    at++
  }
}
