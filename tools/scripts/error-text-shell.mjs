// For error-text-code.mjs: where shell's code is, in a script or in a workflow's `run:` commands. Quoted text (which may
// span lines) and comments aren't code; a quote's opening is, since a comparison's words may be the literal it opens.
// In a workflow only `run:` is shell: its other values are metadata, never code.

/** A `run:` key, in a step or a list item, and what follows it on its line. */
const runKey = /^(\s*)(-\s+)?run:[ \t]*(\S.*)?$/u
/** A block scalar's indicator (`|`, `>-`), whose lines below are the command. */
const blockScalar = /^[|>][-+]?\s*(?:#.*)?$/u

/** Reads shell a range at a time, its quotes carried from one range to the next, marking its code and comments. */
class Shell {
  /** The quote open at the end of what was read, if any. */
  quote = undefined

  constructor(source, code, comments) {
    Object.assign(this, {source, code, comments})
  }

  /** Reads `source` from `start` to `end`. */
  read(start, end) {
    const {source, code} = this
    for (let index = start; index < end; index += 1) {
      const character = source[index]
      if (this.quote) {
        if (character === '\\' && this.quote === '"') index += 1
        else if (character === this.quote) this.quote = undefined
      } else if (character === '#' && (index === start || /\s/u.test(source[index - 1]))) {
        const lineEnd = source.indexOf('\n', index)
        const commentEnd = lineEnd < 0 || lineEnd > end ? end : lineEnd
        this.comments.fill(1, index, commentEnd)
        index = commentEnd - 1
      } else {
        if (character === '"' || character === "'") this.quote = character
        code[index] = 1
      }
    }
  }
}

/** The masks of a shell script: `code` 1 for code, `comments` 1 in a comment. */
export function shellCode(source) {
  const code = new Uint8Array(source.length)
  const comments = new Uint8Array(source.length)
  new Shell(source, code, comments).read(0, source.length)
  return {code, comments}
}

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

/** The masks of a workflow's YAML: its `run:` commands read as shell, a block's lines together; all else not code. */
export function workflowCode(source) {
  const code = new Uint8Array(source.length)
  const comments = new Uint8Array(source.length)
  let block
  for (const {start, text} of lines(source)) {
    const indent = /^\s*/u.exec(text)[0].length
    if (block && (text.trim() === '' || indent > block.indent)) {
      block.shell.read(start, start + text.length + 1)
      continue
    }
    block = undefined
    const run = runKey.exec(text)
    if (!run) continue
    const shell = new Shell(source, code, comments)
    const value = run[3] ?? ''
    const command = start + text.length - value.length
    if (blockScalar.test(value)) block = {indent: run[1].length + (run[2]?.length ?? 0), shell}
    else shell.read(command, start + text.length)
  }
  return {code, comments}
}
