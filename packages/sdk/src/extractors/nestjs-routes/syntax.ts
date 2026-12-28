// Expressions as a decorator or call takes them: literals the reader can use (strings, numbers, arrays and objects of
// them) and everything else kept as written, never evaluated.
import {MAX_TYPE_ARGUMENT_TOKENS} from './constants.ts'
import {is, type Token} from './lexer.ts'

/**
 * An argument or a value in one: a string (or a template literal without substitutions), a number as written, a
 * boolean, an array, an object literal's properties by key (a shorthand property's value is its name, a spread's key is
 * `...`), or anything else (a name, a member, a call, a template literal with substitutions) as written.
 */
export type Expr =
  | {readonly kind: 'str'; readonly value: string}
  | {readonly kind: 'number'; readonly text: string}
  | {readonly kind: 'bool'; readonly value: boolean}
  | {readonly kind: 'array'; readonly items: readonly Expr[]}
  | {readonly kind: 'object'; readonly properties: readonly (readonly [string, Expr])[]}
  | {readonly kind: 'other'; readonly text: string}

/** The string `expr` is, if it is one. */
export function asStr(expr: Expr | undefined): string | undefined {
  return expr?.kind === 'str' ? expr.value : undefined
}

/** A property's value as `property` finds it: the value (`undefined` when the literal has none), or why it can't be told. */
export type Property = {readonly found: Expr | undefined} | {readonly unknown: string}

/**
 * The value of the object property `key`: `{found: undefined}` when the object literal has none, and `{unknown}`, the
 * spread (`...options`) or the expression as written, when it can't be told. JavaScript keeps a key's last value, so a
 * spread after the key, or anywhere when the literal doesn't name the key, may set it; and an expression that isn't an
 * object literal may have any property.
 */
export function property(expr: Expr, key: string): Property {
  if (expr.kind !== 'object') return {unknown: written(expr)}
  let found: Property = {found: undefined}
  for (const [name, value] of expr.properties) {
    if (name === key) found = {found: value}
    else if (name === '...') found = {unknown: `...${written(value)}`}
  }
  return found
}

/** `expr` as written, with strings in single quotes and one space where the source had any. */
export function written(expr: Expr): string {
  switch (expr.kind) {
    case 'str':
      return `'${expr.value.replaceAll('\\', '\\\\').replaceAll("'", "\\'")}'`
    case 'number':
    case 'other':
      return expr.text
    case 'bool':
      return String(expr.value)
    case 'array':
      return `[${expr.items.map(written).join(', ')}]`
    case 'object':
      if (!expr.properties.length) return '{}'
      else return `{ ${expr.properties.map(([key, value]) => propertyWritten(key, value)).join(', ')} }`
  }
}

function propertyWritten(key: string, value: Expr): string {
  if (key === '...') return `...${written(value)}`
  else if (value.kind === 'other' && key === value.text) return key
  else return `${key}: ${written(value)}`
}

/** `tokens` as written: their text, with one space where the source had whitespace or a comment between two. */
export function writtenTokens(tokens: readonly Token[]): string {
  let text = ''
  for (const [index, token] of tokens.entries()) {
    if (index > 0 && token.spaced) text += ' '
    text += token.text
  }
  return text
}

/**
 * The index of the token that closes the bracket opened at `open` (`(`, `[` or `{`), when it is in `tokens`: the
 * tokenizer matched the brackets, so this never searches.
 */
export function closing(tokens: readonly Token[], open: number): number | undefined {
  const closer = tokens[open]?.closer
  if (closer === undefined) return undefined
  const close = open + closer
  return close < tokens.length ? close : undefined
}

/**
 * The index past the type arguments `<…>` at `open`, or `open` when there are none there: a `<` that nothing closes
 * within `MAX_TYPE_ARGUMENT_TOKENS` tokens, or before a `;`, is a comparison.
 */
export function skipAngles(tokens: readonly Token[], open: number): number {
  if (!is(tokens[open], '<')) return open
  let depth = 0
  const end = Math.min(tokens.length, open + MAX_TYPE_ARGUMENT_TOKENS)
  for (let index = open; index < end; index++) {
    const token = tokens[index]!
    if (is(token, '<')) depth++
    else if (is(token, '>')) {
      depth--
      if (depth === 0) return index + 1
    } else if (is(token, ';')) return open
    else {
      const close = closing(tokens, index)
      if (close !== undefined) index = close
    }
  }
  return open
}

/**
 * `tokens` split at their top-level commas, an empty last part (a trailing comma) left out; type arguments `<…>` count
 * as nesting when `angles` is set, as they do in parameter lists.
 */
export function split(tokens: readonly Token[], angles: boolean): Token[][] {
  const parts: Token[][] = []
  let depth = 0
  let angle = 0
  let start = 0
  for (const [index, token] of tokens.entries()) {
    if (token.kind !== 'punct') continue
    const text = token.text
    if (text === '(' || text === '[' || text === '{') depth++
    else if (text === ')' || text === ']' || text === '}') depth = Math.max(0, depth - 1)
    else if (text === '<' && angles) angle++
    else if (text === '>' && angles) angle = Math.max(0, angle - 1)
    else if (text === ',' && depth === 0 && angle === 0) {
      parts.push(tokens.slice(start, index))
      start = index + 1
    }
  }
  if (start < tokens.length) parts.push(tokens.slice(start))
  return parts
}

/** The arguments a call's or decorator's parentheses hold. */
export function argumentsOf(tokens: readonly Token[]): Expr[] {
  return split(tokens, false).map(expression)
}

/** The expression `tokens` hold. */
export function expression(tokens: readonly Token[]): Expr {
  const first = tokens[0]
  const last = tokens.at(-1)
  if (!first || !last) return {kind: 'other', text: ''}
  const other: Expr = {kind: 'other', text: writtenTokens(tokens)}
  const enclosed = closing(tokens, 0) === tokens.length - 1
  if (tokens.length === 1 && (first.kind === 'str' || first.kind === 'template')) {
    return first.value === undefined ? other : {kind: 'str', value: first.value}
  } else if (tokens.length === 1 && first.kind === 'number') return {kind: 'number', text: first.text}
  else if (tokens.length === 1 && first.kind === 'ident' && (first.text === 'true' || first.text === 'false')) {
    return {kind: 'bool', value: first.text === 'true'}
  } else if (tokens.length === 2 && is(first, '-') && last.kind === 'number') return {kind: 'number', text: writtenTokens(tokens)}
  else if (is(first, '[') && enclosed) return {kind: 'array', items: argumentsOf(tokens.slice(1, -1))}
  else if (is(first, '{') && enclosed) return object(tokens.slice(1, -1))
  else return other
}

/**
 * An object literal's properties; one that isn't `key: value`, shorthand or a spread (a method) makes the whole literal
 * kept as written.
 */
function object(tokens: readonly Token[]): Expr {
  const properties: [string, Expr][] = []
  const whole: Expr = {kind: 'other', text: `{ ${writtenTokens(tokens)} }`}
  for (const part of split(tokens, false)) {
    const [name, colon] = part
    if (is(name, '...')) {
      properties.push(['...', expression(part.slice(1))])
      continue
    } else if (part.length === 1 && name!.kind === 'ident') {
      properties.push([name!.text, {kind: 'other', text: name!.text}])
      continue
    } else if (!name || !is(colon, ':')) return whole
    let key: string
    if (name.kind === 'ident' || name.kind === 'number') key = name.text
    else if (name.kind === 'str') key = name.value ?? ''
    else return whole
    properties.push([key, expression(part.slice(2))])
  }
  return {kind: 'object', properties}
}
