// Where text breaks into lines: between words first, then inside a word at its own break points, in balanced lines
// (text.ts measures with it, and the view draws exactly the lines it gives).

const separator = /[_./\-,: ]/u

/** Splits `text` before each index where `boundary(previous, current)` holds. */
function split(text: string, boundary: (previous: string, current: string) => boolean): string[] {
  const pieces: string[] = []
  let start = 0
  for (let index = 1; index < text.length; index++) {
    if (boundary(text.charAt(index - 1), text.charAt(index))) {
      pieces.push(text.slice(start, index))
      start = index
    }
  }
  pieces.push(text.slice(start))
  return pieces.filter(piece => piece.length > 0)
}

/**
 * The room a list change keeps before an item it gained or lost for its sign, the change's icon (an em space, an em wide
 * as the icon is): the sign belongs to what follows it, so a line never breaks right after it.
 */
export const signRoom = '\u2003'

/**
 * `text` split where a line breaks first: after `_ . / - , :` or a space, and
 * before `(` (unless a space or a sign's room, `signRoom`, precedes it). Joined, the pieces are `text`.
 */
export function segments(text: string): string[] {
  return split(
    text,
    (previous, current) =>
      (separator.test(previous) && !separator.test(current)) || (current === '(' && previous !== ' ' && previous !== signRoom),
  )
}

/** A piece split where a line breaks next, when the piece alone is too long: case changes (`Order|Status`) and letter–digit changes. */
export function subsegments(piece: string): string[] {
  return split(
    piece,
    (previous, current) =>
      (/[a-z0-9]/u.test(previous) && /[A-Z]/u.test(current)) ||
      (/[A-Za-z]/u.test(previous) && /\d/u.test(current)) ||
      (/\d/u.test(previous) && /[A-Za-z]/u.test(current)),
  )
}

/** `text` split after each space: its words, each with the space that follows it. Joined, the words are `text`. */
export function words(text: string): string[] {
  return split(text, previous => previous === ' ')
}

/**
 * The pieces a line may break between, coarsest first: words (`words`); a word wider than `room` at its separators
 * (`segments`); a segment still wider at its case and digit changes (`subsegments`). So a line never breaks inside an
 * identifier that fits on one, and breaks inside one only where it must, at its own break points.
 */
function breakPieces(text: string, room: number, width: (text: string) => number): string[] {
  return words(text).flatMap(word =>
    width(word) <= room ? [word] : segments(word).flatMap(segment => (width(segment) <= room ? [segment] : subsegments(segment))),
  )
}

/** Greedy lines of `pieces` within `room`: a piece fills a line while it fits. */
function fill(pieces: readonly string[], room: number, width: (text: string) => number): string[] {
  const lines: string[] = []
  let line = ''
  for (const piece of pieces) {
    if (!line || width(line + piece) <= room) line += piece
    else {
      lines.push(line)
      line = piece
    }
  }
  if (line) lines.push(line)
  return lines
}

/** How close, in CSS px, `balance` narrows a text's lines: well under a character, so the lines it settles on are the most even. */
const balancePrecision = 1

/**
 * The fewest lines `pieces` take within `room`, as even as their break points allow: the narrowest measure that still
 * takes no more lines than filling `room` does, found by bisection. So a wrapped name splits near its middle
 * (`index_member_identity_` / `signing_keys_on_account_id`), never leaving one short piece alone on its last line.
 */
function balance(pieces: readonly string[], room: number, width: (text: string) => number): string[] {
  const greedy = fill(pieces, room, width)
  if (greedy.length < 2) return greedy
  let low = Math.max(...pieces.map(width)),
    high = room
  while (high - low > balancePrecision) {
    const middle = (low + high) / 2
    if (fill(pieces, middle, width).length <= greedy.length) high = middle
    else low = middle
  }
  return fill(pieces, high, width)
}

/**
 * The lines of `text` within `room`: whole when it fits, else broken between words before inside them
 * (`breakPieces`), in as few lines as it takes, balanced (`balance`). A part still wider than a whole line is never
 * broken inside a word: it starts a line, cut short with an ellipsis, and the text ends there (`wrapCut`), its whole in
 * a tooltip.
 */
export function wrapText(text: string, room: number, width: (text: string) => number): string[] {
  if (!text) return ['']
  const pieces = breakPieces(text, room, width)
  const tooWide = pieces.findIndex(piece => width(piece) > room)
  if (tooWide < 0) return balance(pieces, room, width)
  const lines = fill(pieces.slice(0, tooWide), room, width)
  const offset = pieces.slice(0, tooWide).join('').length
  // The start of the rest that fits with its ellipsis, a character at least: grown a code point at a time, so a symbol
  // outside the BMP stays whole and only the starts it could show are measured.
  let cut = ''
  for (const character of text.slice(offset)) {
    if (cut && width(`${cut}${character}…`) > room) break
    cut += character
  }
  lines.push(`${cut}…`)
  return lines
}

/** Whether `wrapText` cut `text` short to make `lines`: joining them no longer gives the text back. */
export function wrapCut(text: string, lines: readonly string[]): boolean {
  return lines.join('') !== text
}
