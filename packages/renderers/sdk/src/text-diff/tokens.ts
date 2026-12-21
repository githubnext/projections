// Tokenizers: a text as the items a text diff aligns (align.ts), its lines or its words (sentences: passage.ts).

/** One line of text and the terminator that ended it (`''` for a final line without one). */
export interface Line {
  /** The line's text, without its terminator. */
  text: string
  /** The terminator that ended the line: LF, CRLF, CR, or none for a final line without one. */
  eol: '' | '\n' | '\r\n' | '\r'
}

/** Each line terminator as the `eol` it ends a line with. */
const terminators: Record<string, Line['eol']> = {'\n': '\n', '\r\n': '\r\n', '\r': '\r'}

/** Splits text into lines, keeping each line's terminator. A trailing terminator ends the last line rather than starting an empty one. */
export function splitLines(text: string): Line[] {
  const lines: Line[] = []
  const pattern = /\r\n|\n|\r/gu
  let start = 0
  for (let match = pattern.exec(text); match; match = pattern.exec(text)) {
    lines.push({text: text.slice(start, match.index), eol: terminators[match[0]] ?? ''})
    start = match.index + match[0].length
  }
  if (start < text.length) lines.push({text: text.slice(start), eol: ''})
  return lines
}

/** Splits text into words, runs of space and single marks of punctuation: the tokens a word diff compares, which spell the text. */
export const wordTokens = (text: string): string[] => text.match(/\s+|[\p{L}\p{N}_]+|[^\s\p{L}\p{N}_]/gu) ?? []
