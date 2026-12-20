// The stage rules' Rust reads of the definition's inputs (see stages-rust.mjs): however the definition is reached
// (`cx.definition()["inputs"]`, a variable bound from it, a parameter, `request["definition"]["inputs"]`), but not
// another document's `inputs` field, such as rustdoc's `sig["inputs"]`.
import {lineAt} from './stages-text.mjs'

/**
 * Reads of the inputs: an `["inputs"]` index, `.get("inputs")` or `.pointer("/inputs…")` on a value, an `inputs()`
 * method, and the SDK's `input` helper.
 */
const inputReads = [
  /\[\s*"inputs"\s*\]/gu,
  /\.\s*get\s*\(\s*"inputs"\s*\)/gu,
  /\.\s*pointer\s*\(\s*"\/inputs\b/gu,
  /\.\s*inputs\s*\(\s*\)/gu,
  /(?<!\bfn\s+)(?<![\w.])(?:\w+::)*input\s*\(/gu,
]

/** The receiver a read is on, as written before it on its line: `cx.definition()`, `d`, `value["sig"]`. */
const receiverBefore = (code, at) => {
  const line = code.slice(code.lastIndexOf('\n', at - 1) + 1, at)
  return /[\w.()[\]"]*$/u.exec(line)[0]
}

/** A string key a receiver ends with: `sig` of `value["sig"]`, `definition` of `request["definition"]`. */
const lastKey = receiver => /\[\s*"([^"]*)"\s*\]$/u.exec(receiver)?.[1]

const escape = text => text.replaceAll(/[.*+?^${}()|[\]\\]/gu, '\\$&')

/**
 * Whether `name` is bound in `code` from another document's field, never from the definition: `let x = value["sig"]`
 * or `if let Some(x) = value.get("parenthesized")`, whose right side indexes a key and doesn't name the definition.
 */
function boundFromAnotherDocument(code, name) {
  const binding = new RegExp(`\\blet\\s+(?:Some\\(\\s*)?(?:mut\\s+)?${escape(name)}\\b[^=;]*=([^;{]*)`, 'gu')
  const sides = [...code.matchAll(binding)].map(([, side]) => side)
  const keyed = side => /\[\s*"[^"]*"\s*\]|\.\s*get\s*\(\s*"[^"]*"\s*\)/u.test(side)
  return sides.length > 0 && sides.every(side => keyed(side) && !/\bdefinition\b/u.test(side))
}

/** Whether a read on `receiver` is of another document's `inputs` field rather than the definition's. */
function anotherDocument(code, receiver) {
  const key = lastKey(receiver)
  if (key !== undefined) return key !== 'definition'
  const variable = /^(?:\w+\.)*(\w+)$/u.exec(receiver)?.[1]
  return variable !== undefined && variable !== 'definition' && boundFromAnotherDocument(code, variable)
}

/** The reads of the definition's inputs in `code`, but those inside `entries` (each `{open, close}`). */
export function rustReads(file, code, entries) {
  const reads = []
  for (const [index, pattern] of inputReads.entries()) {
    for (const read of code.matchAll(pattern)) {
      if (entries.some(({open, close}) => read.index > open && read.index < close)) continue
      // The index, get and pointer reads are on a value; a value of another document isn't the definition.
      const receiver = index < 3 ? receiverBefore(code, read.index) : ''
      if (receiver && anotherDocument(code, receiver)) continue
      reads.push({file, line: lineAt(code, read.index), text: `${receiver}${read[0].trim()}`})
    }
  }
  return reads
}
