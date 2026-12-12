// Signature text cut into the tokens its diff aligns on.

/** A double-quoted string literal from its opening `"`, escapes and all, up to where it closes or can't go on. */
const literalBody = /"(?:[^"\\\n]|\\[^\n])*/uy
/** Any other token: a name or number, a run of white space, or any other one character (a bracket, a `|`, a `:`). */
const otherToken = /[\p{L}\p{N}_$]+|\s+|[^\p{L}\p{N}_$\s]/uy

/**
 * Signature text cut into the units its diff aligns on and marks whole: joined, they are the text. A double-quoted
 * string literal, escapes and all, is one token because it is one value: a union's members
 * (`"trunk-3c8p" | "trunk-4c1p"`) share their quotes and prefixes, and aligned on those, the members inserted before one
 * would borrow its `"trunk-`, marking part of the unchanged member and leaving part of the new one unmarked. Whole, an
 * added member is marked whole and the member after it not at all. Everything else is a name or number, a run of white
 * space or one other character (`otherToken`).
 *
 * A `"` that no `"` closes on its line is a character of its own. Its literal ends where it could go no further, and
 * every `"` before that point would read the rest of the line the same way and end there too, so none of them is tried
 * again: the text is read once, however many quotes it escapes.
 */
export function tokenize(text: string): string[] {
  const tokens: string[] = []
  // Where the last literal that never closed stopped: a `"` before it opens none either.
  let unclosed = 0
  for (let at = 0; at < text.length;) {
    let token: string | undefined
    if (text.charAt(at) === '"' && at >= unclosed) {
      literalBody.lastIndex = at
      const body = literalBody.exec(text)?.[0] ?? '"'
      if (text.charAt(at + body.length) === '"') token = `${body}"`
      else unclosed = at + body.length
    }
    if (token === undefined) {
      otherToken.lastIndex = at
      token = otherToken.exec(text)?.[0] ?? text.charAt(at)
    }
    tokens.push(token)
    at += token.length
  }
  return tokens
}
