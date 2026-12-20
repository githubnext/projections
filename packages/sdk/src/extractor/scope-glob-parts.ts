// The parts of a scope glob (packages/cli/src/runtime/scope.rs) `globset` parses with some lookahead, for
// ./scope-glob-parse.ts: a star, which may be `**`, and a class.

import {last, type Token, Unparsed} from './scope-glob-token.ts'

/** Sets `range`'s end to `end`, which mustn't come before its start. */
function extend(range: [string, string], end: string): void {
  range[1] = end
  if ((end.codePointAt(0) ?? 0) < (range[0].codePointAt(0) ?? 0)) throw new Unparsed()
}

/** The class after a `[`, read with the parser's `bump` and `peek`. */
export function characterClass(bump: () => string | undefined, peek: () => string | undefined): Token {
  const ranges: [string, string][] = []
  let negated = false
  if (peek() === '!' || peek() === '^') {
    bump()
    negated = true
  }
  let first = true
  let inRange = false
  for (;;) {
    const character = bump()
    if (character === undefined) throw new Unparsed()
    if (character === ']') {
      if (!first) break
      ranges.push([']', ']'])
    } else if (character === '-') {
      if (first) ranges.push(['-', '-'])
      else if (inRange) {
        extend(last(ranges), '-')
        inRange = false
      } else inRange = true
    } else {
      if (inRange) extend(last(ranges), character)
      else ranges.push([character, character])
      inRange = false
    }
    first = false
  }
  if (inRange) ranges.push(['-', '-'])
  return {kind: 'class', negated, ranges}
}

/** What parsing a star needs of the parser: its characters, the tokens of the branch it's in, and how many are open. */
export interface Parser {
  bump: () => string | undefined
  peek: () => string | undefined
  /** The character before the last one `bump` gave. */
  previous: () => string | undefined
  branch: () => Token[]
  /** The branches open: one, or more inside alternatives. */
  depth: () => number
}

/** The tokens of a star the parser just read: `*`, or `**`, a recursive one where it stands for whole folders. */
export function star(parser: Parser): void {
  const before = parser.previous()
  const push = (token: Token) => parser.branch().push(token)
  const pair = () => {
    push({kind: 'zeroOrMore'})
    push({kind: 'zeroOrMore'})
  }
  if (parser.peek() !== '*') {
    push({kind: 'zeroOrMore'})
    return
  }
  parser.bump()
  if (parser.branch().length === 0) {
    if (parser.peek() !== undefined && parser.peek() !== '/') pair()
    else {
      push({kind: 'recursivePrefix'})
      parser.bump()
    }
    return
  }
  if (before !== '/' && (parser.depth() <= 1 || (before !== ',' && before !== '{'))) {
    pair()
    return
  }
  let suffix: boolean
  const next = parser.peek()
  if (next === undefined) {
    parser.bump()
    suffix = true
  } else if ((next === ',' || next === '}') && parser.depth() >= 2) suffix = true
  else if (next === '/') {
    parser.bump()
    suffix = false
  } else {
    pair()
    return
  }
  const popped = parser.branch().pop()
  if (popped === undefined) throw new Unparsed()
  if (popped.kind === 'recursivePrefix' || popped.kind === 'recursiveSuffix') push(popped)
  else push({kind: suffix ? 'recursiveSuffix' : 'recursiveZeroOrMore'})
}
