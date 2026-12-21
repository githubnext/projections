// The stage rules' reading of Rust code (see stages-rust.mjs): a file's code without comments or tests, its lines
// where they were.
import {rustItemEnd, rustLexeme} from './rust.mjs'

const blank = text => text.replaceAll(/[^\n]/gu, ' ')

/** A literal `code` keeps: a name or a path (`"inputs"`, `"/inputs/paths"`), never text that could read as code. */
const keptLiteral = /^"[\w/.-]*"$/u

/** A placeholder as long as `token`, its newlines kept: `"…"` with no brace, quote or keyword inside. */
const placeholder = token => `"${token.slice(1, -1).replaceAll(/[^\n]/gu, '_')}"`

/**
 * A Rust file's code, its comments and test-only items (`#[cfg(test)]`) blanked, every character where it was: `masked`
 * with each literal a placeholder of its length, so no brace or keyword in a string is code, and `code` with the
 * literals that name a key back (`"inputs"`), the others still placeholders. An index in one is the same in the other.
 */
export function rustLibraryCode(source) {
  const literals = []
  let masked = source.replaceAll(rustLexeme, (token, ...rest) => {
    if (token.startsWith('/')) return blank(token)
    literals.push({at: rest.at(-2), token})
    return placeholder(token)
  })
  const marker = /#\[cfg\(test\)\]/u
  for (let at = masked.search(marker); at >= 0; at = masked.search(marker)) {
    let item = at + '#[cfg(test)]'.length
    for (let next = /^\s*#\[[^\]]*\]/u.exec(masked.slice(item)); next; next = /^\s*#\[[^\]]*\]/u.exec(masked.slice(item))) {
      item += next[0].length
    }
    const end = rustItemEnd(masked, item)
    masked = masked.slice(0, at) + blank(masked.slice(at, end)) + masked.slice(end)
  }
  let code = ''
  let from = 0
  for (const {at, token} of literals) {
    // A literal in a blanked test item stays blank.
    if (!keptLiteral.test(token) || masked.slice(at, at + token.length) !== placeholder(token)) continue
    code += masked.slice(from, at) + token
    from = at + token.length
  }
  return {masked, code: code + masked.slice(from)}
}
