// Where a signature's structured parameters (api/v0 `signatures[].parameters`) are written in its display text.

import type {Parameter, Signature} from './contract-shapes.js'
import {topLevelGroups, type Group} from './parameter-groups.js'

/** A parameter and where its text is in the signature: `start` to `end`, without the separators around it. */
export interface WrittenParameter {
  parameter: Parameter
  start: number
  end: number
}

/** A signature's parameter list: where it opens (just after its `(`) and closes (at its `)`), and its parameters in written order. */
export interface WrittenParameters {
  open: number
  close: number
  parameters: WrittenParameter[]
}

/** A piece of a parameter list that is no parameter: Python's keyword-only `*` and positional-only `/` markers. */
const marker = /^[*/]$/u
/** A receiver written without a type (Python's `self` and `cls`), which extractors leave out of a signature's parameters. */
const receiver = /^(?:self|cls)$/u
/** A parameter written as a pattern (`{a, b}: Options`, `(x, y): (u32, u32)`), whose name an extractor makes up (`__0`). */
const pattern = /^[{[(]/u

/** A group's pieces between its commas, each trimmed of the white space around it; an empty one (a trailing comma's) is left out. */
function piecesOf(text: string, group: Group): {start: number; end: number; text: string}[] {
  const bounds = [group.open - 1, ...group.commas, group.close]
  return bounds.slice(1).flatMap((end, index) => {
    const from = (bounds[index] ?? 0) + 1
    const raw = text.slice(from, end)
    const trimmed = raw.trim()
    if (!trimmed) return []
    const start = from + raw.indexOf(trimmed)
    return [{start, end: start + trimmed.length, text: trimmed}]
  })
}

/**
 * A parameter's head: its text before its type or default (`name?` of `name?: string`, `public ?string $memo` of
 * `public ?string $memo = null`, `System.String name`), where every language writes its name. A `::` is a path
 * (`global::System.String`), and `=>` or `==` no default.
 */
function headOf(piece: string): string {
  const end = piece.search(/(?<!:):(?!:)|=(?![=>])/u)
  return end < 0 ? piece : piece.slice(0, end)
}

const escaped = (text: string) => text.replaceAll(/[.*+?^${}()|[\]\\]/gu, '\\$&')

/** Whether a head writes `name` as a whole name, not part of a longer one (`id` in `userId`). */
function names(head: string, name: string): boolean {
  if (!name) return false
  return new RegExp(`(?<![\\p{L}\\p{N}_])${escaped(name)}(?![\\p{L}\\p{N}_])`, 'u').test(head)
}

/**
 * Each parameter matched to the piece that names it in its head (`headOf`), or nothing when one names no piece or
 * several. The parameters naming no piece (a destructured one's made-up name, `__0`) take the patterns no parameter names,
 * in order, when they are as many; a receiver without a type (`self`) and a marker (`*`) may be left over.
 */
function assign(parameters: readonly Parameter[], pieces: readonly {text: string}[]): Map<number, Parameter> | undefined {
  const assigned = new Map<number, Parameter>()
  const unnamed: Parameter[] = []
  for (const parameter of parameters) {
    const named = pieces.flatMap((piece, index) => (names(headOf(piece.text), parameter.name) ? [index] : []))
    if (named.length > 1) return undefined
    const [index] = named
    if (index === undefined) unnamed.push(parameter)
    else if (assigned.has(index)) return undefined
    else assigned.set(index, parameter)
  }
  const left = pieces.flatMap((piece, index) => (assigned.has(index) || marker.test(piece.text) ? [] : [index]))
  const open = left.filter(index => !receiver.test(pieces[index]?.text ?? ''))
  if (open.length !== unnamed.length || !open.every(index => pattern.test(pieces[index]?.text ?? ''))) return undefined
  for (const [at, index] of open.entries()) {
    const parameter = unnamed[at]
    if (parameter) assigned.set(index, parameter)
  }
  return assigned
}

/**
 * Where a signature's parameters are written in its text: the first top-level `(…)` group whose pieces (between its
 * top-level commas) are exactly the parameters, each matched by its name (`assign`), however the extractor orders them
 * (GraphQL's are sorted by name). Nothing when no group matches, so the caller compares the texts token by token.
 */
export function writtenParameters(text: string, signature: Signature): WrittenParameters | undefined {
  for (const group of topLevelGroups(text)) {
    const pieces = piecesOf(text, group)
    const assigned = assign(signature.parameters, pieces)
    if (!assigned) continue
    const parameters = pieces.flatMap((piece, index) => {
      const parameter = assigned.get(index)
      return parameter ? [{parameter, start: piece.start, end: piece.end}] : []
    })
    return {open: group.open, close: group.close, parameters}
  }
  return undefined
}
