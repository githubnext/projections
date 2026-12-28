// A class's header and body: its name, and each method with its decorators, parameters and return type. Properties are
// skipped, ending where TypeScript ends them (a `;`, or a line break where the statement can't go on).
import {is, isWord, type Token} from '../lexer.ts'
import {closing, skipAngles, split, writtenTokens} from '../syntax.ts'
import {decorator} from './decorators.ts'
import {bodyStart, propertyEnd} from './ends.ts'
import type {Class, Decorator, Method, Parameter} from './types.ts'

/** Words that modify a member rather than name it, when a name follows them. */
const MODIFIERS = new Set([
  'public',
  'private',
  'protected',
  'static',
  'readonly',
  'async',
  'abstract',
  'override',
  'declare',
  'accessor',
  'get',
  'set',
  'export',
])

/** Words that begin another declaration, so a class header that reaches one has no body. */
const DECLARATIONS = new Set(['class', 'function', 'import', 'export', 'const', 'let', 'var', 'interface'])

/** The class whose `class` keyword is at `at`, with `decorators`, and the index after its body. */
export function classAt(tokens: readonly Token[], at: number, decorators: Decorator[]): [Class, number] {
  let index = at + 1
  const named = tokens[index]
  const hasName = named?.kind === 'ident' && named.text !== 'extends' && named.text !== 'implements'
  if (hasName) index++
  const read: Class = {
    name: hasName ? named.text : '',
    line: tokens[at]!.line,
    decorators,
    methods: [],
    extends: undefined,
    moduleScope: false,
  }
  const open = body(tokens, index)
  if (open === undefined) return [read, index]
  read.extends = heritage(tokens.slice(Math.min(skipAngles(tokens, index), open), open))
  const close = closing(tokens, open)
  if (close === undefined) return [read, tokens.length]
  read.methods = methods(tokens.slice(open + 1, close))
  return [read, close + 1]
}

/** The `extends` clause among a class's heritage clauses, as written. */
function heritage(tokens: readonly Token[]): string | undefined {
  const found = tokens.findIndex(token => isWord(token, 'extends'))
  if (found < 0) return undefined
  const start = found + 1
  let angle = 0
  let index = start
  for (let token = tokens[index]; token; token = tokens[index]) {
    if (is(token, '(') || is(token, '[') || is(token, '{')) index = closing(tokens, index) ?? tokens.length
    else if (is(token, '<')) angle++
    else if (is(token, '>')) angle = Math.max(0, angle - 1)
    else if (angle === 0 && isWord(token, 'implements')) break
    index++
  }
  return writtenTokens(tokens.slice(start, Math.min(index, tokens.length)))
}

/**
 * The index of the `{` that opens the class body, past its type parameters (`const`, `in` and `out` ones included) and
 * heritage clauses; none when the header ends (a `;`, a `}`, a decorator or another declaration) first. Brackets are
 * skipped whole, so each token is visited at most once.
 */
function body(tokens: readonly Token[], from: number): number | undefined {
  let angle = 0
  for (let index = from; index < tokens.length; index++) {
    const token = tokens[index]!
    // `const` (like `in` and `out`, which begin nothing) may modify a type parameter: `class C<const T>`.
    const previous = index > 0 ? tokens[index - 1] : undefined
    const parameter = angle > 0 && isWord(token, 'const') && (is(previous, '<') || is(previous, ','))
    if (token.kind === 'ident' && DECLARATIONS.has(token.text) && !parameter) return undefined
    if (token.kind !== 'punct') continue
    const text = token.text
    if (text === '{' && angle === 0) return index
    else if (text === '(' || text === '[' || text === '{') {
      const close = closing(tokens, index)
      if (close === undefined) return undefined
      index = close
    } else if (text === '<') angle++
    else if (text === '>') angle = Math.max(0, angle - 1)
    else if ([';', '}', ')', ']', '@'].includes(text)) return undefined
  }
  return undefined
}

/** Whether `token` can begin a member's name. */
function startsName(token: Token | undefined): boolean {
  return token !== undefined && (['ident', 'str', 'number'].includes(token.kind) || is(token, '[') || is(token, '*'))
}

/** The methods of a class body. */
function methods(tokens: readonly Token[]): Method[] {
  const found: Method[] = []
  let pending: Decorator[] = []
  let at = 0
  let isStatic = false
  while (at < tokens.length) {
    const token = tokens[at]!
    const read = is(token, '@') ? decorator(tokens, at) : undefined
    if (read) {
      pending.push(read[0])
      at = read[1]
      continue
    }
    if (isWord(token, 'static') && is(tokens[at + 1], '{')) {
      const close = closing(tokens, at + 1)
      at = close === undefined ? tokens.length : close + 1
      pending = []
      continue
    }
    if (token.kind === 'ident' && MODIFIERS.has(token.text) && startsName(tokens[at + 1])) {
      isStatic ||= token.text === 'static'
      at++
      continue
    }
    if (is(token, '*') || is(token, ';')) {
      at++
      continue
    }
    const memberName = name(tokens, at)
    if (!memberName) {
      pending = []
      isStatic = false
      at++
      continue
    }
    let index = memberName[1]
    if (is(tokens[index], '?') || is(tokens[index], '!')) index++
    index = skipAngles(tokens, index)
    const decorators = pending
    pending = []
    if (is(tokens[index], '(')) {
      const [method, next] = methodAt(tokens, index, memberName[0], token.line, decorators, isStatic)
      found.push(method)
      at = next
    } else at = propertyEnd(tokens, index)
    isStatic = false
  }
  return found
}

/** The member name at `at`, as written, and the index after it. */
function name(tokens: readonly Token[], at: number): [string, number] | undefined {
  const token = tokens[at]!
  if (token.kind === 'ident' || token.kind === 'number') return [token.text, at + 1]
  else if (token.kind === 'str') return [token.value ?? '', at + 1]
  else if (!is(token, '[')) return undefined
  const close = closing(tokens, at)
  return close === undefined ? undefined : [writtenTokens(tokens.slice(at, close + 1)), close + 1]
}

/** The method whose parameters open at `open`, and the index after its body (or its `;`). */
function methodAt(
  tokens: readonly Token[],
  open: number,
  methodName: string,
  line: number,
  decorators: Decorator[],
  isStatic: boolean,
): [Method, number] {
  const close = closing(tokens, open) ?? tokens.length
  const parameters = split(tokens.slice(Math.min(open + 1, close), close), true).map(parameter)
  let index = close + 1
  let returns: string | undefined
  if (is(tokens[index], ':')) {
    const start = bodyStart(tokens, index + 1)
    returns = writtenTokens(tokens.slice(index + 1, start))
    index = start
  }
  let next = index
  if (is(tokens[index], '{')) {
    const end = closing(tokens, index)
    next = end === undefined ? tokens.length : end + 1
  } else if (is(tokens[index], ';')) next = index + 1
  return [{name: methodName, line, decorators, parameters, returns, isStatic}, next]
}

/** A parameter: its decorators, then the rest as written. */
function parameter(tokens: readonly Token[]): Parameter {
  const decorators: Decorator[] = []
  let at = 0
  while (is(tokens[at], '@')) {
    const read = decorator(tokens, at)
    if (!read) break
    decorators.push(read[0])
    at = read[1]
  }
  return {decorators, text: writtenTokens(tokens.slice(Math.min(at, tokens.length)))}
}
