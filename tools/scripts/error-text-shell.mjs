// For error-text-code.mjs and error-text-workflow.mjs: where shell's code is. Quoted text (which may span lines), a
// heredoc's body and comments aren't code; a command substitution is, in double quotes or an unquoted heredoc too. A
// quote's opening is code, since a comparison's words may be the literal it opens.

/** A heredoc's start: `<<DOC`, `<<-DOC`, `<<'DOC'` or `<<"DOC"`; a quoted delimiter makes its body literal. */
const heredocStart = /^<<(-?)[ \t]*(['"]?)([A-Za-z_]\w*)\2/u

/** Reads shell a range at a time, its quotes, substitutions and heredocs carried across, marking code and comments. */
export class Shell {
  /** The quote open where reading stopped, if any. */
  quote = undefined
  /** The command substitutions open, innermost last: what closes each, its open parentheses and the quote around it. */
  substitutions = []
  /** A heredoc whose body starts on the next line, then the heredoc being read. */
  pending = undefined
  heredoc = undefined

  constructor(source, code, comments) {
    Object.assign(this, {source, code, comments})
  }

  /** Reads `source` from `start` to `end`, a line at a time. */
  read(start, end) {
    let from = start
    while (from < end) {
      const newline = this.source.indexOf('\n', from)
      const to = newline < 0 || newline >= end ? end : newline + 1
      this.line(from, to)
      from = to
    }
  }

  /** Reads the line from `from` to `to`: a heredoc's body, its delimiter, or shell. */
  line(from, to) {
    const text = this.source.slice(from, to).trim()
    if (this.heredoc && text === this.heredoc.delimiter) this.heredoc = undefined
    else if (this.heredoc?.literal) return
    else if (this.heredoc) this.characters(from, to, 'heredoc')
    else this.characters(from, to, undefined)
    if (this.source[to - 1] === '\n' && this.pending) {
      this.heredoc = this.pending
      this.pending = undefined
    }
  }

  /**
   * Reads the characters from `from` to `to`, as if in `inside`: `heredoc` for an unquoted heredoc's body, which reads
   * as double quotes do but for a `"`, which is its text.
   */
  characters(from, to, inside) {
    if (inside && !this.substitutions.length) this.quote = inside
    for (let index = from; index < to; index += 1) index = this.character(index, from, to)
    if (inside && !this.substitutions.length) this.quote = undefined
  }

  /** Reads the character at `index` of the line from `from` to `to`; the index of the last character it read. */
  character(index, from, to) {
    const {source} = this
    const character = source[index]
    if (this.quote === "'") {
      if (character === "'") this.quote = undefined
    } else if (this.quote === '"' || this.quote === 'heredoc') return this.quoted(index)
    else if (character === '#' && (index === from || /\s/u.test(source[index - 1]))) {
      this.comments.fill(1, index, to)
      return to
    } else return this.command(index)
    return index
  }

  /** Reads the character at `index` inside double quotes, where only a substitution is code; the last index read. */
  quoted(index) {
    const {source, code} = this
    const character = source[index]
    if (character === '\\') return index + 1
    else if (character === '"' && this.quote === '"') this.quote = undefined
    else if (source.startsWith('$(', index)) {
      this.substitutions.push({close: ')', parentheses: 1, quote: this.quote})
      this.quote = undefined
      code.fill(1, index, index + 2)
      return index + 1
    } else if (character === '`') {
      this.substitutions.push({close: '`', quote: this.quote})
      this.quote = undefined
      code[index] = 1
    }
    return index
  }

  /** Reads the character at `index` in code: a quote, a heredoc's start, a substitution's end, or code; the last index read. */
  command(index) {
    const {source, code} = this
    const character = source[index]
    const heredoc = source.startsWith('<<<', index) ? null : heredocStart.exec(source.slice(index, index + 80))
    code[index] = 1
    if (this.closes(character)) return index
    else if (character === '"' || character === "'") this.quote = character
    else if (heredoc) {
      this.pending = {delimiter: heredoc[3], literal: heredoc[2] !== ''}
      code.fill(1, index, index + heredoc[0].length)
      return index + heredoc[0].length - 1
    }
    return index
  }

  /** Whether `character` closes the innermost substitution, returning to the quote around it. */
  closes(character) {
    const open = this.substitutions.at(-1)
    if (!open) return false
    if (open.close === ')' && character === '(') open.parentheses += 1
    else if (open.close === ')' && character === ')') open.parentheses -= 1
    const closed = (open.close === ')' && open.parentheses === 0) || (open.close === '`' && character === '`')
    if (closed) {
      this.substitutions.pop()
      this.quote = open.quote
    }
    return closed
  }
}

/** The masks of a shell script: `code` 1 for code, `comments` 1 in a comment. */
export function shellCode(source) {
  const code = new Uint8Array(source.length)
  const comments = new Uint8Array(source.length)
  new Shell(source, code, comments).read(0, source.length)
  return {code, comments}
}
