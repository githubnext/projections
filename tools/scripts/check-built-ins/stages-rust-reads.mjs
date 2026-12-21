// The stage rules' Rust reads of the definition's inputs (see stages-rust.mjs): however the definition is reached
// (`cx.definition()["inputs"]`, a variable or parameter holding it, `request["definition"]["inputs"]`). Two things
// aren't reads: an index into another document by another key (`value["sig"]["inputs"]`), and a read its line, or the
// line above, marks with `// projections: not the definition's inputs (<what it is>)`, such as rustdoc's JSON.
import {lineAt} from './stages-text.mjs'

/** The reads on a value: an `["inputs"]` index, `.get("inputs")` and `.pointer("/inputs…")`, its first segment only. */
const valueReads = [/\[\s*"inputs"\s*\]/gu, /\.\s*get\s*\(\s*"inputs"\s*(?:,\s*)?\)/gu, /\.\s*pointer\s*\(\s*"\/inputs(?=[/"])/gu]

/** The reads that need no receiver: an `inputs()` method, and the SDK's `input` helper. */
const otherReads = [/\.\s*inputs\s*\(\s*\)/gu, /(?<!\bfn\s+)(?<![\w.])(?:\w+::)*input\s*\(/gu]

/** The marker that says a read is of another document's `inputs`, not the definition's. */
const marker = /\/\/\s*projections:\s*not the definition's inputs\b/u

const openers = {')': '(', ']': '['}

/** The index of the bracket that opens the one closing at `close`, scanning back. */
function opening(code, close) {
  let depth = 0
  for (let at = close; at >= 0; at--) {
    if (code[at] === code[close]) depth++
    else if (code[at] === openers[code[close]] && --depth === 0) return at
  }
  return 0
}

/** The index just before `at`'s trailing whitespace, newlines included. */
const skipSpace = (code, at) => {
  let index = at
  while (index > 0 && /\s/u.test(code[index - 1])) index--
  return index
}

/**
 * The receiver an access at `at` is on, read back across whitespace and newlines: a path of names, calls, indexes,
 * `.`, `::` and `?` (`cx.definition()`, `value["sig"]`), without its whitespace; empty when nothing receives it, as for
 * an array literal (`let keys = ["inputs"]`).
 */
export function receiverBefore(code, at) {
  let start = skipSpace(code, at)
  for (;;) {
    const before = code[start - 1]
    if (before === ')' || before === ']') start = opening(code, start - 1)
    else if (/\w/u.test(before ?? '')) {
      while (start > 0 && /\w/u.test(code[start - 1])) start--
      const joined = skipSpace(code, start)
      if (!/[.:?]/u.test(code[joined - 1] ?? '')) break
      start = joined
    } else if (before === '.' || before === '?' || before === ':') start = skipSpace(code, start - 1)
    else break
  }
  return code.slice(start, at).replaceAll(/\s/gu, '')
}

/** Whether a receiver indexes another document by another key: `sig` of `value["sig"]`, not `request["definition"]`. */
const anotherKey = receiver => {
  const key = /\[\s*"([^"]*)"\s*\]$/u.exec(receiver)?.[1]
  return key !== undefined && key !== 'definition'
}

/** The reads of the definition's inputs in `code`, but those inside `entries` (each `{open, close}`) or marked in `lines`. */
export function rustReads(file, code, entries, lines) {
  const reads = []
  const marked = line => [line, line - 1].some(number => marker.test(lines[number - 1] ?? ''))
  const add = (read, receiver) => {
    if (entries.some(({open, close}) => read.index > open && read.index < close)) return
    const line = lineAt(code, read.index)
    if (marked(line)) return
    reads.push({file, line, text: `${receiver}${read[0].replaceAll(/\s/gu, '')}`})
  }
  for (const pattern of valueReads) {
    for (const read of code.matchAll(pattern)) {
      const receiver = receiverBefore(code, read.index)
      if (receiver && !anotherKey(receiver)) add(read, receiver)
    }
  }
  for (const pattern of otherReads) for (const read of code.matchAll(pattern)) add(read, '')
  return reads
}
