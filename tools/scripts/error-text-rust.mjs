// For check-error-text.mjs: a Rust file's source with its test-only items (`#[cfg(test)]`, a test module included)
// blanked, line for line, so what follows them is still checked and lines keep their numbers.

/** An attribute line, such as `#[cfg(test)]` or `#[allow(…)]`. */
const attribute = /^\s*#\[/u
const testOnly = /^\s*#\[cfg\(test\)\]/u

/**
 * Follows Rust's braces through its code, past those in comments, strings and character literals: `depth` is how many
 * are open, and `state` what a line left open (a block comment or a string).
 */
export class Braces {
  depth = 0
  /** @type {'code' | 'block-comment' | {raw: number} | 'string'} */
  state = 'code'

  /** Reads `line`, counting the braces of its code. */
  read(line) {
    let index = 0
    while (index < line.length) index = this.step(line, index)
  }

  /** Reads the character at `index` of `line`, and returns the index after what it read. */
  step(line, index) {
    if (this.state === 'block-comment') return this.blockComment(line, index)
    else if (this.state === 'string') return this.string(line, index)
    else if (typeof this.state === 'object') return this.rawString(line, index)
    else return this.code(line, index)
  }

  blockComment(line, index) {
    const end = line.indexOf('*/', index)
    if (end < 0) return line.length
    this.state = 'code'
    return end + 2
  }

  string(line, index) {
    if (line[index] === '\\') return index + 2
    if (line[index] === '"') this.state = 'code'
    return index + 1
  }

  rawString(line, index) {
    const close = `"${'#'.repeat(this.state.raw)}`
    const end = line.indexOf(close, index)
    if (end < 0) return line.length
    this.state = 'code'
    return end + close.length
  }

  code(line, index) {
    const rest = line.slice(index)
    const raw = /^b?r(#*)"/u.exec(rest)
    if (rest.startsWith('//')) return line.length
    else if (rest.startsWith('/*')) {
      this.state = 'block-comment'
      return index + 2
    } else if (raw) {
      this.state = {raw: raw[1].length}
      return index + raw[0].length
    } else if (line[index] === '"') {
      this.state = 'string'
      return index + 1
    } else if (line[index] === "'") return characterEnd(line, index)
    else {
      if (line[index] === '{') this.depth += 1
      else if (line[index] === '}') this.depth -= 1
      return index + 1
    }
  }
}

/** The index after a character literal starting at `index` (`'{'`, `'\''`), or after the `'` of a lifetime. */
function characterEnd(line, index) {
  const literal = /^'(?:\\(?:u\{[0-9a-fA-F]+\}|x[0-9a-fA-F]{2}|.)|[^\\'])'/u.exec(line.slice(index))
  return literal ? index + literal[0].length : index + 1
}

/**
 * The index after the item `#[cfg(test)]` at `start` marks in `lines`: past its other attributes, then one line (`mod
 * tests;`) or, when that line opens a brace, through the line that closes it.
 */
function afterTestItem(lines, start) {
  let index = start + 1
  while (index < lines.length && attribute.test(lines[index])) index += 1
  const braces = new Braces()
  for (; index < lines.length; index += 1) {
    braces.read(lines[index])
    if (braces.depth <= 0) break
  }
  return index + 1
}

/** `source`, a Rust file, with each test-only item's lines blanked. */
export function withoutTests(source) {
  const lines = source.split('\n')
  for (let index = 0; index < lines.length; index += 1) {
    if (!testOnly.test(lines[index])) continue
    const end = afterTestItem(lines, index)
    lines.fill('', index, end)
    index = end - 1
  }
  return lines.join('\n')
}
