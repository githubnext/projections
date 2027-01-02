// For error-text-code.mjs: where a workflow's code is. Only its `run:` commands are shell: a block scalar's lines read
// together, and an inline value as the command it is, inside its quotes when quoted. Its other values are metadata.
// Decoding keeps offsets, so a single-quoted value's `''` reads as the quote it is, but a double-quoted one's `\"` reads
// as a space and a quote: a comparison written that way (rare; a block scalar needs no escapes) can pass unseen.
import {Shell} from './error-text-shell.mjs'

/** A `run:` key, in a step or a list item, and what follows it on its line. */
const runKey = /^(\s*)(-\s+)?run:[ \t]*(\S.*)?$/u
/** A block scalar's header (`|`, `>-`, `|2`, `>+1`), whose lines below are the command. */
const blockScalar = /^[|>](?:[1-9][-+]?|[-+][1-9]?)?\s*(?:#.*)?$/u
/** A quoted inline value, and what its quotes escape: `''` in single quotes, `\"` and `\\` in double ones. */
const quotedValue = /^(['"])(.*)\1\s*(?:#.*)?$/u
const escapes = {"'": /''/gu, '"': /\\["\\]/gu}

/** The lines of `source`, each with the offset it starts at. */
function lines(source) {
  const found = []
  let start = 0
  for (const text of source.split('\n')) {
    found.push({start, text})
    start += text.length + 1
  }
  return found
}

/**
 * The inline `run:` value at `offset` in `units` (the source's code units), as shell: a quoted one's escapes decoded in
 * place, each to a space and the character it stands for, so offsets stay. The range to read, inside its quotes.
 */
function inline(units, offset, value) {
  const quoted = quotedValue.exec(value)
  if (!quoted) return [offset, offset + value.length]
  const inner = offset + 1
  for (const escape of quoted[2].matchAll(escapes[quoted[1]])) {
    units[inner + escape.index] = ' '
    units[inner + escape.index + 1] = escape[0][1]
  }
  return [inner, inner + quoted[2].length]
}

/**
 * The masks of a workflow's YAML (`code`, `comments`) and `decoded`, its source with quoted inline commands' escapes
 * decoded in place: its `run:` commands read as shell, all else not code.
 */
export function workflowCode(source) {
  const code = new Uint8Array(source.length)
  const comments = new Uint8Array(source.length)
  const units = source.split('')
  const commands = []
  let block
  for (const {start, text} of lines(source)) {
    const indent = /^\s*/u.exec(text)[0].length
    if (block && (text.trim() === '' || indent > block.indent)) {
      block.lines.push([start, start + text.length + 1])
      continue
    }
    block = undefined
    const run = runKey.exec(text)
    const value = run?.[3] ?? ''
    if (run && blockScalar.test(value)) {
      block = {indent: run[1].length + (run[2]?.length ?? 0), lines: []}
      commands.push(block.lines)
    } else if (run && value) commands.push([inline(units, start + text.length - value.length, value)])
  }
  const decoded = units.join('')
  for (const ranges of commands) {
    const shell = new Shell(decoded, code, comments)
    for (const [from, to] of ranges) shell.read(from, to)
  }
  return {code, comments, decoded}
}
