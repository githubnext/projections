// For check-error-text.mjs: a Rust file's source with its test-only items (`#[cfg(test)]` and the item it marks, a
// test module included) blanked to spaces, newlines kept, so what follows them is still checked and lines and offsets
// keep their places.

const testOnly = '#[cfg(test)]'

/**
 * Reads Rust source a character at a time, telling its code from its comments (nested, as Rust nests them), strings
 * (raw ones too) and character literals: `code` is called with each character of code and its index.
 */
export class Reader {
  /** How many block comments are open. */
  depth = 0
  /** @type {'code' | 'string' | {raw: number}} */
  state = 'code'
  /** Where the outermost open block comment starts, and the comments read so far, as `[start, end]` ranges. */
  commentStart = 0
  comments = []

  /** Reads `source` from `index`, calling `code(character, index)` for code until it returns true; the index after. */
  read(source, start, code) {
    let index = start
    while (index < source.length) {
      const next = this.step(source, index)
      if (next === undefined) {
        if (code(source[index], index)) return index + 1
        index += 1
      } else index = next
    }
    return index
  }

  /** Where the comment, string or character literal at `index` ends, or undefined when `index` is code. */
  step(source, index) {
    const rest = source.slice(index, index + 2)
    if (this.depth) return this.inComment(source, index, rest)
    else if (this.state === 'string') return this.inString(source, index)
    else if (typeof this.state === 'object') return this.inRawString(source, index)
    else return this.opening(source, index, rest)
  }

  inComment(source, index, rest) {
    if (rest === '/*') this.depth += 1
    else if (rest === '*/') this.depth -= 1
    else return index + 1
    if (!this.depth) this.comments.push([this.commentStart, index + 2])
    return index + 2
  }

  inString(source, index) {
    if (source[index] === '\\') return index + 2
    if (source[index] === '"') this.state = 'code'
    return index + 1
  }

  inRawString(source, index) {
    const close = `"${'#'.repeat(this.state.raw)}`
    if (!source.startsWith(close, index)) return index + 1
    this.state = 'code'
    return index + close.length
  }

  opening(source, index, rest) {
    const raw = rawStringOpening(source, index)
    const previous = source[index - 1] ?? ''
    if (rest === '//') {
      this.comments.push([index, lineEnd(source, index)])
      return lineEnd(source, index)
    } else if (rest === '/*') {
      this.depth = 1
      this.commentStart = index
      return index + 2
    } else if (raw && !/\w/u.test(previous)) {
      this.state = {raw: raw[1].length}
      return index + raw[0].length
    } else if (source[index] === '"') {
      this.state = 'string'
      return index + 1
    } else if (source[index] === "'") return characterEnd(source, index)
    else return undefined
  }
}

/** The opening of a raw string at `index` (`r"`, `br##"`), its `#`s however many, or undefined. */
function rawStringOpening(source, index) {
  let at = index
  if (source[at] === 'b') at += 1
  if (source[at] !== 'r') return undefined
  at += 1
  const hashes = at
  while (source[at] === '#') at += 1
  if (source[at] !== '"') return undefined
  return [source.slice(index, at + 1), source.slice(hashes, at)]
}

/** The index of the newline that ends the line `index` is on, or the source's end. */
function lineEnd(source, index) {
  const end = source.indexOf('\n', index)
  return end < 0 ? source.length : end
}

/** The index after a character literal starting at `index` (`'{'`, `'\''`), or after the `'` of a lifetime. */
function characterEnd(source, index) {
  const literal = /^'(?:\\(?:u\{[0-9a-fA-F]+\}|x[0-9a-fA-F]{2}|.)|[^\\'\n])'/u.exec(source.slice(index, index + 12))
  return literal ? index + literal[0].length : index + 1
}

/**
 * The index after the item that starts at `index` (after its `#[cfg(test)]`): through the `;` that ends it (`mod
 * tests;`, `use …;`) or the brace that closes its body, past its other attributes, signature (a `;` in its brackets,
 * as in `[u8; 4]`, and a const generic's braces included) and comments.
 */
function itemEnd(source, index) {
  let depth = 0
  let nested = 0
  let opened = false
  let previous = ' '
  return new Reader().read(source, index, character => {
    const opening = '([{'.includes(character)
    const closing = ')]}'.includes(character)
    // Before the body, a brace in the signature's brackets (`[u8; { 1 + 1 }]`) or a const generic's (`Foo<{ 1 + 1 }>`,
    // after its `<`, `,` or `=`) only nests.
    const generic = character === '{' && '<,='.includes(previous)
    if (!/\s/u.test(character)) previous = character
    if (!opened && (nested > 0 || generic) && (opening || closing)) nested += opening ? 1 : -1
    else if (character === '{') {
      depth += 1
      opened = true
    } else if (character === '}') depth -= 1
    else if (opening) nested += 1
    else if (closing) nested -= 1
    return (opened && depth === 0) || (!opened && depth === 0 && nested === 0 && character === ';')
  })
}

/** `source`, a Rust file, with each test-only item (marked in its code, not a comment or string) blanked to spaces. */
export function withoutTests(source) {
  const reader = new Reader()
  let kept = ''
  let from = 0
  while (from < source.length) {
    let marked
    reader.read(source, from, (character, index) => {
      if (source.startsWith(testOnly, index)) marked = index
      return marked !== undefined
    })
    if (marked === undefined) break
    const end = itemEnd(source, marked + testOnly.length)
    kept += source.slice(from, marked) + source.slice(marked, end).replaceAll(/[^\n]/gu, ' ')
    from = end
  }
  return kept + source.slice(from)
}
