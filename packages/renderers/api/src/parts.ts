// Where a signature wraps: between its parameters, so each moves to the next line whole.

/**
 * Where a signature may wrap: the spaces after a `,` in its parameter list (or at its top level), before and after `→`,
 * and around a top-level `|` or `&`, so a parameter, a response or a union member moves to the next line whole. A line
 * break (between overloads, one per line) always ends a part, so no part holds two lines: one would be drawn as a box
 * two lines tall, and the parts after it would follow its first line, before the next overload's start.
 */
export function parameterBreaks(text: string): number[] {
  const breaks: number[] = []
  let depth = 0,
    quoted = false,
    escaped = false
  for (const [index, character] of text.split('').entries()) {
    if (character === '\n') {
      breaks.push(index)
      continue
    }
    if (quoted) {
      if (escaped) escaped = false
      else if (character === '\\') escaped = true
      else if (character === '"') quoted = false
      continue
    }
    if (character === '"') quoted = true
    else if ('([{<'.includes(character)) depth++
    // `->` and `=>` are arrows, not closing brackets.
    else if (')]}>'.includes(character) && !(character === '>' && '-='.includes(text[index - 1] ?? ''))) {
      depth = Math.max(0, depth - 1)
    } else if (character === ' ') {
      const previous = text[index - 1],
        next = text[index + 1]
      if (
        (previous === ',' && depth <= 1) ||
        previous === '→' ||
        next === '→' ||
        (depth === 0 && (previous === '|' || previous === '&' || next === '|' || next === '&'))
      ) {
        breaks.push(index)
      }
    }
  }
  return breaks
}

/**
 * Runs cut into the parts between `breaks` (indices of spaces or line breaks in their joined text, which no part holds):
 * each part the pieces of the runs it covers, in order.
 */
export function partsAt<T extends {text: string}>(runs: readonly T[], breaks: readonly number[]): T[][] {
  const parts: T[][] = []
  let part: T[] = []
  let offset = 0
  const pending = [...breaks]
  for (const run of runs) {
    let from = 0
    for (let at = pending[0]; at !== undefined && at < offset + run.text.length; at = pending[0]) {
      pending.shift()
      if (at - offset > from) part.push({...run, text: run.text.slice(from, at - offset)})
      parts.push(part)
      part = []
      from = at - offset + 1
    }
    if (from < run.text.length) part.push({...run, text: run.text.slice(from)})
    offset += run.text.length
  }
  parts.push(part)
  return parts
}
