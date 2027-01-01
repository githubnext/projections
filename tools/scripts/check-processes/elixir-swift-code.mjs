// How the Elixir and Swift entries of `processes/chokepoint` (./ruby-php-elixir-swift.mjs) read code: its comments and
// the contents of its strings blanked, line breaks kept, so a word in either starts nothing and findings keep their lines.
import {blanked} from './c-family.mjs'
import {OPENING_CHARS, delimitedEnd, lineEnd, skip} from './ruby-php-code.mjs'

/** A sigil's opening in Elixir, and its delimiter: a heredoc's triple quotes before a string's quote. */
const ELIXIR_SIGIL = /^~[A-Za-z]+("""|'''|[/|"'([{<])/u
/** A string's, charlist's or heredoc's opening in Elixir: triple quotes before one. */
const ELIXIR_QUOTE = /^(?:"""|'''|"|')/u

/** The end of an Elixir heredoc whose contents start at `from`: after the triple quotes, `opener`, that close it. */
function heredocClose(text, from, opener) {
  const end = text.indexOf(opener, from)
  return end === -1 ? text.length : end + opener.length
}

/** `text`, Elixir, with its comments and the contents of its strings, charlists, heredocs and sigils blanked. */
export function elixirCode(text) {
  const out = [...text]
  let index = 0
  while (index < text.length) {
    const character = text[index]
    const sigil = ELIXIR_SIGIL.exec(text.slice(index, index + OPENING_CHARS))
    const quote = ELIXIR_QUOTE.exec(text.slice(index, index + OPENING_CHARS))?.[0]
    if (character === '#') index = skip(out, index, lineEnd(text, index))
    else if (character === '?' && !/[\w?!]/u.test(text[index - 1] ?? '')) {
      // A character's code point, `?a` or `?\n`: its character is never a comment's or a string's opening.
      index += text[index + 1] === '\\' ? 3 : 2
    } else if (sigil || quote) {
      const opener = sigil ? sigil[1] : quote
      const from = index + (sigil ? sigil[0].length : opener.length)
      const end = opener.length === 1 ? delimitedEnd(text, from, opener) : heredocClose(text, from, opener)
      blanked(out, from, end - opener.length)
      index = end
    } else index++
  }
  return out.join('')
}

/** The end of Swift's block comment that opens at `index`: after the `*\/` that closes it, nested ones included. */
function swiftCommentEnd(text, index) {
  let depth = 0
  let end = index
  while (end < text.length) {
    if (text.startsWith('/*', end)) {
      depth++
      end += 2
    } else if (text.startsWith('*/', end)) {
      depth--
      end += 2
      if (depth === 0) return end
    } else end++
  }
  return text.length
}

/** `text`, Swift, with its comments (block comments nest) and the contents of its strings, raw and multiline, blanked. */
export function swiftCode(text) {
  const out = [...text]
  let index = 0
  while (index < text.length) {
    const raw = /^(#*)("""|")/u.exec(text.slice(index, index + OPENING_CHARS))
    if (text.startsWith('//', index)) index = skip(out, index, lineEnd(text, index))
    else if (text.startsWith('/*', index)) index = skip(out, index, swiftCommentEnd(text, index))
    else if (raw && (raw[1] === '' || text[index - 1] !== '#')) {
      const [opening, hashes, quote] = raw
      const closer = quote + hashes
      const from = index + opening.length
      let end = from
      while (end < text.length && !text.startsWith(closer, end) && (quote.length === 3 || text[end] !== '\n')) {
        end += text[end] === '\\' && hashes === '' ? 2 : 1
      }
      blanked(out, from, Math.min(end, text.length))
      index = end + closer.length
    } else index++
  }
  return out.join('')
}
