// How deep the runner's matcher nests a scope glob's regular expression (packages/extractors/sdk/src/runner_globs.rs),
// for ./scope-glob-parse.ts. regex-syntax, its parser, counts a level for each group, alternation, sequence of more than
// one item, repetition and bracketed class, and for a class's union of more than one member.

import {MAX_EXPRESSION_NESTING, RECURSIVE_NESTING} from './constants.ts'
import type {Token, Written} from './scope-glob-token.ts'

/**
 * What the runner's matcher writes for each token whose writing is fixed: `?` is `[^/]`, `*` is `[^/]*`, `**\/` is
 * `(?:/?|.*\/)`, `/**\/` is `(?:/|/.*\/)` and a trailing `/**` is `/` then `.*`.
 */
const FIXED: Record<Exclude<Token['kind'], 'literal' | 'class' | 'alternates'>, Written> = {
  any: {items: 1, nesting: 1},
  zeroOrMore: {items: 1, nesting: 2},
  recursivePrefix: {items: 1, nesting: RECURSIVE_NESTING},
  recursiveZeroOrMore: {items: 1, nesting: RECURSIVE_NESTING},
  recursiveSuffix: {items: 2, nesting: 1},
}

/** How many items the runner's matcher writes for `character`: its UTF-8 bytes, each one. */
function bytes(character: string): number {
  return Buffer.byteLength(character)
}

/**
 * What the runner's matcher writes for `token`: a literal is its bytes; a class is bracketed, and a union of its members'
 * bytes when more than one (a range writes its start's bytes and its end's, the last of one and the first of the other
 * a range); and alternatives are what their parser noted as it closed them.
 */
function written(token: Token): Written {
  if (token.kind === 'literal') return {items: bytes(token.character), nesting: 0}
  else if (token.kind === 'class') {
    const members = token.ranges.reduce((sum, [start, end]) => sum + (start === end ? bytes(start) : bytes(start) + bytes(end) - 1), 0)
    return {items: 1, nesting: members === 1 ? 1 : 2}
  } else if (token.kind === 'alternates') return token.written
  else return FIXED[token.kind]
}

/**
 * How deep `tokens` nest as the runner's matcher writes them in a sequence, a level more when that holds more than one
 * item, or `undefined` when they write nothing.
 */
function sequenceNesting(tokens: readonly Token[]): number | undefined {
  let items = 0
  let nesting = 0
  for (const token of tokens) {
    const each = written(token)
    items += each.items
    nesting = Math.max(nesting, each.nesting)
  }
  if (items === 0) return undefined
  else if (items === 1) return nesting
  else return nesting + 1
}

/**
 * What the runner's matcher writes for alternatives of `branches`: nothing when no branch writes anything, else a group,
 * holding an alternation of those that do when more than one does.
 */
export function alternatesWritten(branches: readonly Token[][]): Written {
  const parts = branches.map(sequenceNesting).filter(nesting => nesting !== undefined)
  if (parts.length === 0) return {items: 0, nesting: 0}
  else if (parts.length === 1) return {items: 1, nesting: Math.max(...parts) + 1}
  else return {items: 1, nesting: Math.max(...parts) + 2}
}

/** Whether the runner's matcher's regular expression for `tokens`, the sequence `(?-u)^…$`, nests too deep to parse. */
export function nestsTooDeep(tokens: readonly Token[]): boolean {
  return 1 + tokens.reduce((deepest, token) => Math.max(deepest, written(token).nesting), 0) > MAX_EXPRESSION_NESTING
}
