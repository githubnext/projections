// The tokens of Rust source for ci-rust.ts, without a parser: words (identifiers, keywords, numbers) and punctuation,
// each with its place, skipping what can't hold code: line and block comments (nested), string literals (across
// lines, escapes included), raw strings (`r#"…"#`, `br"…"`), character literals (`'"'`, `'\''`) and lifetimes' quotes.

/** A place in a file's lines: line and column, both from 0. */
export interface Place {
  line: number
  column: number
}

export interface Token extends Place {
  /** The word or punctuation; `LITERAL` for a string, raw string or character literal, whose text doesn't matter. */
  text: string
  word: boolean
  /** The line it ends on: a string's can be past the line it starts on. */
  end: number
}

/** The text of a literal's token. */
export const LITERAL = 'literal'

const wordChar = /\w/u
/** A character literal from its opening quote: `'x'`, `'\n'`, `'\''`, `'\x7f'`, `'\u{1F600}'`. */
const charLiteral = /^'(?:\\(?:u\{[0-9a-fA-F]+\}|x[0-9a-fA-F]{2}|.)|[^\\'\n])'/u

/** A cursor over a file's lines, from a place on. */
class Cursor {
  readonly lines: readonly string[]
  line: number
  column: number
  constructor(lines: readonly string[], {line, column}: Place) {
    this.lines = lines
    this.line = line
    this.column = column
  }
  get text(): string {
    return this.lines[this.line] ?? ''
  }
  get done(): boolean {
    return this.line >= this.lines.length
  }
  next(): void {
    this.line++
    this.column = 0
  }
  /**
   * Moves past `pattern`'s first match from the cursor on, across lines, that `done` accepts; `pattern` is global, and
   * `done` sees each match in turn.
   */
  skipTo(pattern: RegExp, done: (match: string) => boolean): void {
    while (!this.done) {
      pattern.lastIndex = this.column
      for (let match = pattern.exec(this.text); match; match = pattern.exec(this.text)) {
        this.column = match.index + match[0].length
        if (done(match[0])) return
      }
      this.next()
    }
  }
  /** Moves past a string's closing quote, from inside it: an escaped quote (`\\"`) doesn't close it. */
  skipString(): void {
    this.skipTo(/\\.|"/gu, match => match === '"')
  }
  /** Moves past a raw string's end (`"#`, `"`), from inside it: a raw string has no escapes. */
  skipRaw(end: string): void {
    this.skipTo(new RegExp(end, 'gu'), () => true)
  }
  /** Moves past a block comment whose `/*` is at the cursor, nested ones included. */
  skipComment(): void {
    let depth = 0
    this.skipTo(/\/\*|\*\//gu, match => (depth += match === '/*' ? 1 : -1) === 0)
  }
}

/** A word, and the raw string it opens when it's `r`, `br` or `cr` followed by `#`s and a quote. */
function word(cursor: Cursor): Token & {rawEnd?: string} {
  const {text, line, column} = cursor
  let end = column
  while (end < text.length && wordChar.test(text[end] ?? '')) end++
  const value = text.slice(column, end)
  cursor.column = end
  const plain = {text: value, word: true, line, column, end: line}
  // A raw identifier (`r#type`) is one word, and never a keyword.
  if (value === 'r' && text[end] === '#' && wordChar.test(text[end + 1] ?? '')) {
    let after = end + 1
    while (after < text.length && wordChar.test(text[after] ?? '')) after++
    cursor.column = after
    return {...plain, text: text.slice(column, after)}
  }
  if (!['r', 'br', 'cr'].includes(value)) return plain
  const hashes = /^#*/u.exec(text.slice(end))?.[0] ?? ''
  if (text[end + hashes.length] !== '"') return plain
  cursor.column = end + hashes.length + 1
  return {...plain, rawEnd: `"${hashes}`}
}

/** The tokens of a file from a place on. */
export function* tokens(lines: readonly string[], from: Place): Generator<Token> {
  const cursor = new Cursor(lines, from)
  while (!cursor.done) {
    const {text, column} = cursor
    const char = text[column]
    if (char === undefined || text.startsWith('//', column)) cursor.next()
    else if (/\s/u.test(char)) cursor.column++
    else if (text.startsWith('/*', column)) cursor.skipComment()
    else if (char === '"') {
      const start = cursor.line
      cursor.column++
      cursor.skipString()
      yield {text: LITERAL, word: false, line: start, column, end: cursor.line}
    } else if (char === "'") {
      const literal = charLiteral.exec(text.slice(column))?.[0]
      cursor.column += literal?.length ?? 1
      if (literal !== undefined) yield {text: LITERAL, word: false, line: cursor.line, column, end: cursor.line}
    } else if (wordChar.test(char)) {
      const {rawEnd, ...token} = word(cursor)
      if (rawEnd !== undefined) cursor.skipRaw(rawEnd)
      yield rawEnd === undefined ? token : {...token, text: LITERAL, word: false, end: cursor.line}
    } else {
      cursor.column++
      yield {text: char, word: false, line: cursor.line, column, end: cursor.line}
    }
  }
}

/**
 * The tokens from just inside an attribute's closing `]` on, past it and the attributes that follow
 * (`#[test]`, `#[allow(…)]`).
 */
export function* afterAttributes(lines: readonly string[], from: Place): Generator<Token> {
  let depth = 1
  let hash: Token | undefined
  for (const token of tokens(lines, from)) {
    if (depth > 0) {
      if (token.text === '[') depth++
      else if (token.text === ']') depth--
    } else if (hash && token.text === '[') {
      depth = 1
      hash = undefined
    } else if (token.text === '#' && !hash) hash = token
    else {
      yield* tokens(lines, hash ?? token)
      return
    }
  }
}

/** A `cfg` attribute that starts its line: where its condition's `(` is, and whether it's an inner one (`#![cfg(…)]`). */
export interface CfgAttribute {
  /** The line of its `#`. */
  line: number
  open: Place
  inner: boolean
}

/** The tokens that start an outer (`#[cfg(`) or inner (`#![cfg(`) `cfg` attribute, after its `#`. */
const outerCfg = ['[', 'cfg', '(']
const innerCfg = ['!', '[', 'cfg', '(']

/**
 * The `cfg` attributes of a file that start their lines, read from its tokens: never one in a comment, a doc comment or
 * a string, whatever the line looks like.
 */
export function cfgAttributes(lines: readonly string[]): CfgAttribute[] {
  const all = [...tokens(lines, {line: 0, column: 0})]
  const found: CfgAttribute[] = []
  for (const [index, token] of all.entries()) {
    if (token.text !== '#' || lines[token.line]?.search(/\S/u) !== token.column) continue
    const follows = (expected: readonly string[]) => expected.every((text, offset) => all[index + 1 + offset]?.text === text)
    const inner = follows(innerCfg)
    if (!inner && !follows(outerCfg)) continue
    const open = all[index + (inner ? innerCfg.length : outerCfg.length)]
    if (open) found.push({line: token.line, open: {line: open.line, column: open.column}, inner})
  }
  return found
}
