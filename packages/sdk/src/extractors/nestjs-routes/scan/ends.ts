// Where a member or a declaration ends: a method's return type at its body, a property at its `;` or where TypeScript's
// automatic semicolon insertion ends it, and a `const` declarator's type annotation and value likewise.
import {is, type Token} from '../lexer.ts'
import {closing} from '../syntax.ts'

/** Tokens after which a `{` begins an object type rather than a method's body. */
const TYPE_CONTINUES = [':', '|', '&', ',', '=>', '(', '<', '?']

/** Where a return type that starts at `from` ends: at the method's body `{`, its `;`, or the end of the class body. */
export function bodyStart(tokens: readonly Token[], from: number): number {
  let depth = 0
  let angle = 0
  for (let index = from; index < tokens.length; index++) {
    const token = tokens[index]!
    if (token.kind !== 'punct') continue
    const top = depth === 0 && angle === 0
    const afterType = index === from || TYPE_CONTINUES.some(text => is(tokens[index - 1], text))
    const text = token.text
    if ((text === '{' || text === ';') && top && !afterType) return index
    else if (text === ';' && top) return index
    else if (text === '(' || text === '[' || text === '{') depth++
    else if (text === ')' || text === ']' || text === '}') depth = Math.max(0, depth - 1)
    else if (text === '<') angle++
    else if (text === '>') angle = Math.max(0, angle - 1)
  }
  return tokens.length
}

/** Tokens that end an expression, so a line break after one ends the statement unless the next line continues it. */
export function endsExpression(token: Token): boolean {
  if (token.kind === 'punct') return [')', ']', '}', '++', '--', '!'].includes(token.text)
  else return true
}

/** Tokens that continue the statement on the line before. */
export function continues(token: Token): boolean {
  if (token.kind === 'punct') return !['@', '*', '#', '{', '}', '++', '--', '!', '~'].includes(token.text)
  else if (token.kind === 'ident') return ['as', 'satisfies', 'instanceof', 'in'].includes(token.text)
  else return false
}

/** Whether a line break before `token`, after `previous`, ends the statement. */
export function breaksAfter(previous: Token, token: Token): boolean {
  return token.line > previous.line && endsExpression(previous) && !continues(token)
}

/**
 * Where the property starting at `from` ends: after its `;`, before a decorator, or at a line break where the statement
 * can't go on.
 */
export function propertyEnd(tokens: readonly Token[], from: number): number {
  let depth = 0
  for (let index = from; index < tokens.length; index++) {
    const token = tokens[index]!
    if (depth === 0 && index > from && (is(token, '@') || breaksAfter(tokens[index - 1]!, token))) return index
    if (token.kind !== 'punct') continue
    const text = token.text
    if (text === ';' && depth === 0) return index + 1
    else if (text === '(' || text === '[' || text === '{') depth++
    else if (text === ')' || text === ']' || text === '}') depth = Math.max(0, depth - 1)
  }
  return tokens.length
}

/**
 * Whether a declarator's value ends at `end`: a `,` or `;` follows, nothing does, or a line break the next line doesn't
 * continue. In a value, unlike among a class's members, a line starting with `*` multiplies.
 */
export function valueEnds(tokens: readonly Token[], end: number): boolean {
  const next = tokens[end]
  if (!next) return true
  const previous = tokens[end - 1]!
  const continued = continues(next) || is(next, '*')
  return is(next, ',') || is(next, ';') || (next.line > previous.line && endsExpression(previous) && !continued)
}

/**
 * Where a value that starts at `from` ends: at a `,` or `;` outside its brackets, or a line break where the statement
 * can't go on.
 */
export function declaratorEnd(tokens: readonly Token[], from: number): number {
  let at = from
  for (;;) {
    const close = closing(tokens, at)
    at = close === undefined ? at + 1 : close + 1
    if (at >= tokens.length || valueEnds(tokens, at)) return at
  }
}

/**
 * Where a type annotation starting at `from` ends: at the `=`, `,` or `;` outside its brackets and type arguments, or a
 * line break where the statement can't go on (`declare const PREFIX: string`, then the next declaration).
 */
export function annotationEnd(tokens: readonly Token[], from: number): number {
  let angle = 0
  let at = from
  for (let token = tokens[at]; token; token = tokens[at]) {
    const previous = tokens[Math.max(at, 1) - 1]!
    if (at > from && angle === 0 && breaksAfter(previous, token)) return at
    const close = closing(tokens, at)
    if (close !== undefined) {
      at = close + 1
      continue
    }
    if (is(token, '<')) angle++
    else if (is(token, '>')) angle = Math.max(0, angle - 1)
    else if ((is(token, '=') || is(token, ',') || is(token, ';')) && angle === 0) return at
    at++
  }
  return at
}
