// A module's enums, its `export` lists and re-exports, and the names a destructuring pattern binds.
import {is, isWord, type Token} from '../lexer.ts'
import {closing, split, writtenTokens} from '../syntax.ts'
import type {Enum, Export} from './types.ts'

/**
 * The enum declared at `at` (its `enum` keyword), each member with its initializer as written (`exported` when the
 * declaration is), added to `found`; returns the index past its body.
 */
export function enumeration(tokens: readonly Token[], at: number, exported: boolean, found: Enum[]): number | undefined {
  const name = tokens[at + 1]
  if (name?.kind !== 'ident') return undefined
  const open = at + 2
  const close = is(tokens[open], '{') ? closing(tokens, open) : undefined
  if (close === undefined) return undefined
  const members: [string, string | undefined][] = []
  for (const part of split(tokens.slice(open + 1, close), false)) {
    const [first, equals] = part
    let member: string
    if (first?.kind === 'ident') member = first.text
    else if (first?.kind === 'str') member = first.value ?? ''
    else continue
    const value = is(equals, '=') && part.length > 2 ? writtenTokens(part.slice(2)) : undefined
    members.push([member, value])
  }
  found.push({name: name.text, members, exported, line: name.line})
  return close + 1
}

/**
 * The names the `export` declaration at `at` exports by list or from another module (`export { a as b }`,
 * `export { a } from './a'`, `export * from './a'`, `export * as a from './a'`), added to `found`; `undefined` for any
 * other `export`, whose declaration is read as any other is. Type-only exports export no value.
 */
export function exports(tokens: readonly Token[], at: number, found: Export[]): number | undefined {
  const from = (index: number): string | undefined => {
    const source = tokens[index + 1]
    if (source?.kind !== 'str' || !isWord(tokens[index], 'from')) return undefined
    return source.value
  }
  const next = tokens[at + 1]
  if (!next) return undefined
  if (is(next, '*')) {
    const [alias, name] = [tokens[at + 2], tokens[at + 3]]
    const aliased = isWord(alias, 'as') && (name?.kind === 'ident' || name?.kind === 'str')
    const exported = aliased ? (name.value ?? name.text) : '*'
    const index = aliased ? at + 4 : at + 2
    const source = from(index)
    if (source === undefined) return undefined
    found.push({exported, local: '*', source})
    return index + 2
  }
  if (isWord(next, 'type') && is(tokens[at + 2], '{')) {
    const close = closing(tokens, at + 2)
    return close === undefined ? undefined : close + 1
  }
  if (!is(next, '{')) return undefined
  const close = closing(tokens, at + 1)
  if (close === undefined) return undefined
  const source = from(close + 1)
  const name = (token: Token) => token.value ?? token.text
  for (const part of split(tokens.slice(at + 2, close), false)) {
    const [local, alias, exported] = part
    if (isWord(local, 'type') && part.length > 1) continue
    else if (part.length === 1) found.push({exported: name(local!), local: name(local!), source})
    else if (part.length === 3 && isWord(alias, 'as')) found.push({exported: name(exported!), local: name(local!), source})
  }
  return source === undefined ? close + 1 : close + 3
}

/**
 * The names a destructuring pattern's `tokens` (inside its braces or brackets) binds, nested patterns' included: each
 * name a `,`, `=` or a pattern's end follows, so not a property a `:` renames (`{ key: name }`), a default value
 * (`{ x = PATH }`) or a computed key (`{ [key]: name }`).
 */
export function boundNames(tokens: readonly Token[]): Token[] {
  const names: Token[] = []
  let at = 0
  for (let token = tokens[at]; token; token = tokens[at]) {
    const close = closing(tokens, at)
    const computedKey = is(token, '[') && close !== undefined && is(tokens[close + 1], ':')
    if (is(token, '=')) {
      at = defaultEnd(tokens, at + 1)
      continue
    } else if (computedKey) {
      at = close + 2
      continue
    } else if (token.kind === 'ident' && binds(tokens[at + 1])) names.push(token)
    at++
  }
  return names
}

/** Whether a name `next` follows is bound: a `,`, `=` or a pattern's end, or nothing. */
function binds(next: Token | undefined): boolean {
  return next === undefined || [',', '=', '}', ']'].some(end => is(next, end))
}

/** Where a default value that starts at `from` ends: at the `,` or the pattern's end outside its brackets. */
function defaultEnd(tokens: readonly Token[], from: number): number {
  let at = from
  for (let token = tokens[at]; token; token = tokens[at]) {
    if ([',', '}', ']'].some(end => is(token, end))) return at
    const close = closing(tokens, at)
    at = close === undefined ? at + 1 : close + 1
  }
  return at
}
