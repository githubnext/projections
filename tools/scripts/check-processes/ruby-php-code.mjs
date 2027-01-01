// How the Ruby and PHP entries of `processes/chokepoint` (./ruby-php-elixir-swift.mjs) read code: its comments and the
// contents of its strings blanked, line breaks kept, so a word in either starts nothing and findings keep their lines.
import {blanked} from './c-family.mjs'

/** The most characters a heredoc's, sigil's or raw string's opening is looked for in, past where it may start. */
export const OPENING_CHARS = 80
/** The most characters before a `/` read to tell a method's name and a space (`split /,/`) before it. */
const WORD_BEFORE_CHARS = 64

/** The closing delimiter of each opening one that pairs. */
const PAIRS = {'(': ')', '[': ']', '{': '}', '<': '>'}

/** The end of a literal `opener` opens at `index` (its contents from `from`): after its closer, with escapes and nesting. */
export function delimitedEnd(text, from, opener) {
  const closer = PAIRS[opener] ?? opener
  let depth = 0
  let end = from
  while (end < text.length) {
    if (text[end] === '\\') end += 2
    else if (text[end] === closer && depth === 0) return end + 1
    else {
      if (closer !== opener && text[end] === opener) depth++
      else if (closer !== opener && text[end] === closer) depth--
      end++
    }
  }
  return text.length
}

/** `out`'s characters from `from` to `to` blanked, and where code goes on from: `to`. */
export function skip(out, from, to) {
  blanked(out, from, to)
  return to
}

/** The end of the line `index` is on (its line break's index, or the text's end). */
export function lineEnd(text, index) {
  const end = text.indexOf('\n', index)
  return end === -1 ? text.length : end
}

/** The end of a heredoc whose body starts on the line after `index` and ends on the line `terminator` alone (indented) ends. */
function heredocEnd(text, index, terminator) {
  const body = text.indexOf('\n', index)
  if (body === -1) return text.length
  const closing = new RegExp(String.raw`^[ \t]*${terminator}\b`, 'mu')
  const match = closing.exec(text.slice(body + 1))
  if (match === null) return text.length
  else return body + 1 + match.index + match[0].length
}

/** The characters after which a `/` in Ruby starts a regular expression rather than dividing. */
const RUBY_BEFORE_REGEX = new Set('(,=:[!&|?{};+-*%<>~^')

/** The words after which a `/` in Ruby starts a regular expression rather than dividing. */
const RUBY_REGEX_AFTER_WORD = /(?:^|[^\w$@])(?:if|unless|when|and|or|not|return|then|elsif|while|until|in)$/u

/** Whether a `/` at `index` in Ruby `text` starts a regular expression: after an operator, a keyword or a method's name and a space. */
function rubyRegexAt(text, index, previous) {
  if (previous === '' || RUBY_BEFORE_REGEX.has(previous)) return true
  const before = text.slice(0, index)
  return (
    RUBY_REGEX_AFTER_WORD.test(before.trimEnd()) || (/[a-z_]\w*[ \t]+$/u.test(before.slice(-WORD_BEFORE_CHARS)) && text[index + 1] !== ' ')
  )
}

/**
 * `text`, Ruby, with its comments (`#`, `=begin`…`=end`) and the contents of its strings, regular expressions, heredocs
 * and `%` literals blanked. Backticks and `%x` are kept, as they start a program.
 */
export function rubyCode(text) {
  const out = [...text]
  let index = 0
  let previous = ''
  while (index < text.length) {
    const character = text[index]
    const heredoc = /^<<[~-]?(['"]?)([A-Z_]\w*)\1/u.exec(text.slice(index, index + OPENING_CHARS))
    const percent = /^%[qQwWiIrs]?([^\w\s])/u.exec(text.slice(index, index + OPENING_CHARS))
    if (character === '#') index = skip(out, index, lineEnd(text, index))
    else if (text.startsWith('=begin', index) && (index === 0 || text[index - 1] === '\n')) {
      const end = text.indexOf('\n=end', index)
      index = skip(out, index, end === -1 ? text.length : lineEnd(text, end + 1))
    } else if (character === '"' || character === "'") {
      const end = delimitedEnd(text, index + 1, character)
      blanked(out, index + 1, end - 1)
      index = end
      previous = 'x'
    } else if (heredoc && previous !== 'x') {
      index = skip(out, index + heredoc[0].length, heredocEnd(text, index, heredoc[2]))
      previous = 'x'
    } else if (percent && previous !== 'x' && !text.startsWith('%x', index)) {
      const from = index + percent[0].length
      const end = delimitedEnd(text, from, percent[1])
      blanked(out, from, end - 1)
      index = end
      previous = 'x'
    } else if (character === '/' && rubyRegexAt(text, index, previous)) {
      const end = delimitedEnd(text, index + 1, '/')
      blanked(out, index + 1, end - 1)
      index = end
      previous = 'x'
    } else {
      if (!/\s/u.test(character)) previous = /[\w$@)\]}]/u.test(character) ? 'x' : character
      index++
    }
  }
  return out.join('')
}

/**
 * `text`, PHP, with its comments (`//`, `#` but not an attribute's `#[`, `/* *\/`) and the contents of its strings,
 * heredocs and nowdocs blanked. Backticks, which run a shell command, are kept.
 */
export function phpCode(text) {
  const out = [...text]
  let index = 0
  while (index < text.length) {
    const character = text[index]
    const heredoc = /^<<<[ \t]*(['"]?)([A-Za-z_]\w*)\1/u.exec(text.slice(index, index + OPENING_CHARS))
    if (text.startsWith('//', index) || (character === '#' && text[index + 1] !== '[')) index = skip(out, index, lineEnd(text, index))
    else if (text.startsWith('/*', index)) {
      const end = text.indexOf('*/', index + 2)
      index = skip(out, index, end === -1 ? text.length : end + 2)
    } else if (heredoc) index = skip(out, index + heredoc[0].length, heredocEnd(text, index, heredoc[2]))
    else if (character === '"' || character === "'") {
      const end = delimitedEnd(text, index + 1, character)
      blanked(out, index + 1, end - 1)
      index = end
    } else index++
  }
  return out.join('')
}
