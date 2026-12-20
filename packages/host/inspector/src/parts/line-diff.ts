import {alignedItems, alignSequences} from '@githubnext/projections-renderer-sdk/presentation'

/** How each step of the line diff is drawn. */
const marks = {same: ' ', removed: '-', added: '+'} as const

/** A line diff of two texts (the SDK's `alignSequences`: a longest common subsequence), as `-`, `+` and ` ` lines. */
export function lineDiff(before: string, after: string): {kind: ' ' | '-' | '+'; text: string}[] {
  const a = before.split('\n')
  const b = after.split('\n')
  const {steps} = alignSequences(a, b, String, {budget: Infinity, maxDistance: Infinity})
  return alignedItems(a, b, steps).map(({op, item}) => ({kind: marks[op], text: item}))
}
