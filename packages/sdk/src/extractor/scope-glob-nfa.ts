// A scope glob's tokens (./scope-glob-token.ts) as an automaton over a path's UTF-8 bytes, which globset matches: a
// Thompson NFA run a state set at a time, so a match takes time linear in the path, whatever the glob. A backtracking
// regular expression could take exponential time on stars separated by literals (`*a*a*a…b`).

import {BYTE_VALUES} from './constants.ts'
import type {Token} from './scope-glob-token.ts'

/** A state: one that consumes a byte `test` accepts and moves to `next[0]`, or, without `test`, moves to each of `next`. */
interface State {
  test?: (byte: number) => boolean
  next: number[]
}

/** The byte `/`. */
const SEPARATOR = '/'.charCodeAt(0)
const ACCEPT = 0

const isSeparator = (byte: number) => byte === SEPARATOR
const notSeparator = (byte: number) => byte !== SEPARATOR
const anyByte = () => true

/**
 * The bytes a class holds, as globset writes it in a byte regular expression: each member's UTF-8 bytes, and a range
 * from the last byte of its start to the first of its end, with the bytes around those as members of their own.
 */
function classBytes(ranges: [string, string][]): boolean[] {
  const held = Array.from({length: BYTE_VALUES}, () => false)
  for (const [from, to] of ranges) {
    const start = [...Buffer.from(from)]
    const end = [...Buffer.from(to)]
    if (from === to) {
      for (const byte of start) held[byte] = true
      continue
    }
    for (const byte of [...start.slice(0, -1), ...end.slice(1)]) held[byte] = true
    for (let byte = start.at(-1) ?? 0; byte <= (end[0] ?? -1); byte++) held[byte] = true
  }
  return held
}

/**
 * Whether `tokens` write nothing: alternatives, each of whose branches does too, which globset leaves out. Their parser
 * noted what each writes as it closed them, so this reads only `tokens`, never the groups inside them.
 */
function empty(tokens: Token[]): boolean {
  return tokens.every(token => token.kind === 'alternates' && token.written.items === 0)
}

/** The states of a glob's automaton, with [`ACCEPT`] the state past its end. */
class Automaton {
  readonly states: State[] = [{next: []}]

  private add(state: State): number {
    this.states.push(state)
    return this.states.length - 1
  }

  private byte(test: (byte: number) => boolean, next: number): number {
    return this.add({test, next: [next]})
  }

  private either(next: number[]): number {
    return this.add({next})
  }

  /** Any number of bytes `test` accepts, then `next`. */
  private repeated(test: (byte: number) => boolean, next: number): number {
    const loop = this.either([])
    const body = this.byte(test, loop)
    this.states[loop] = {next: [body, next]}
    return loop
  }

  /** `tokens`, then `next`. */
  sequence(tokens: Token[], next: number): number {
    return tokens.reduceRight((after, token) => this.token(token, after), next)
  }

  private token(token: Token, next: number): number {
    if (token.kind === 'literal') {
      return [...Buffer.from(token.character)].reduceRight((after, value) => this.byte(byte => byte === value, after), next)
    }
    if (token.kind === 'class') {
      const held = classBytes(token.ranges)
      return this.byte(byte => held[byte] !== token.negated, next)
    }
    if (token.kind === 'alternates') {
      const branches = token.branches.filter(branch => !empty(branch))
      return branches.length ? this.either(branches.map(branch => this.sequence(branch, next))) : next
    }
    if (token.kind === 'any') return this.byte(notSeparator, next)
    if (token.kind === 'zeroOrMore') return this.repeated(notSeparator, next)
    // `/**`, `**/` and `/**/`: `/` and anything, `/` or nothing, or `/` alone.
    if (token.kind === 'recursiveSuffix') return this.byte(isSeparator, this.repeated(anyByte, next))
    const slash = this.byte(isSeparator, next)
    const across = this.repeated(anyByte, this.byte(isSeparator, next))
    if (token.kind === 'recursivePrefix') return this.either([slash, next, across])
    return this.either([slash, this.byte(isSeparator, across)])
  }

  /** `states` and every state they move to without consuming a byte. */
  private closure(states: number[]): Set<number> {
    const reached = new Set<number>()
    const pending = [...states]
    for (let state = pending.pop(); state !== undefined; state = pending.pop()) {
      if (reached.has(state)) continue
      reached.add(state)
      if (!this.states[state]?.test) pending.push(...(this.states[state]?.next ?? []))
    }
    return reached
  }

  /** Whether `bytes` lead from `start` to [`ACCEPT`]. */
  matches(start: number, bytes: Uint8Array): boolean {
    let current = this.closure([start])
    for (const byte of bytes) {
      const next: number[] = []
      for (const state of current) {
        const {test, next: to} = this.states[state] ?? {next: []}
        if (test?.(byte)) next.push(...to)
      }
      current = this.closure(next)
      if (current.size === 0) return false
    }
    return current.has(ACCEPT)
  }
}

/** `tokens` as a matcher of a path's bytes, as globset matches them. */
export function automaton(tokens: Token[]): (bytes: Uint8Array) => boolean {
  // A glob that is only `**` matches everything.
  if (tokens.length === 1 && tokens[0]?.kind === 'recursivePrefix') return () => true
  const states = new Automaton()
  const start = states.sequence(tokens, ACCEPT)
  return bytes => states.matches(start, bytes)
}
