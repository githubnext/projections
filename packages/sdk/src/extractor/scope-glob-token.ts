// A scope glob's tokens (packages/cli/src/runtime/scope.rs), as `globset` parses them: what ./scope-glob-parse.ts gives.

export type Token =
  | {kind: 'literal'; character: string}
  | {kind: 'any'}
  | {kind: 'zeroOrMore'}
  | {kind: 'recursivePrefix'}
  | {kind: 'recursiveSuffix'}
  | {kind: 'recursiveZeroOrMore'}
  | {kind: 'class'; negated: boolean; ranges: [string, string][]}
  | {kind: 'alternates'; branches: Token[][]; written: Written}

/**
 * What the runner's matcher writes for a token in its regular expression: how many items it adds to the sequence it's
 * in, and how deep the deepest of them nests.
 */
export interface Written {
  items: number
  nesting: number
}

/** Thrown for a glob the runner's matcher doesn't compile, which then matches nothing. */
export class Unparsed extends Error {}

/** `items`' last, which the parser always has: a glob it can't read otherwise doesn't compile. */
export function last<T>(items: T[]): T {
  const item = items.at(-1)
  if (item === undefined) throw new Unparsed()
  return item
}
