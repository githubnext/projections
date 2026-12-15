// Code breakdown, part of extract.mjs: which of a file's lines count. A small scanner reads strings and comments as each language writes them, so a glob such as
// `"src/**\/*.rs"`, a URL or a brace in a string never opens a comment.
import {BLOCK_COMMENTS, HASH_COMMENTS, SLASH_COMMENTS} from './constants.mjs'

/**
 * A text's lines with comments removed and the contents of string literals blanked (their quotes kept, so a line
 * holding only a string still counts), for counting lines and matching braces. Strings are read as the language
 * writes them, so a glob such as `"src/**\/*.rs"` or a URL never opens a comment.
 */
export function codeShape(text, language) {
  if (SLASH_COMMENTS.has(language)) return scan(text, {slash: true, language})
  if (BLOCK_COMMENTS.has(language)) return scan(text, {slash: false, block: true, language})
  if (HASH_COMMENTS.has(language)) return scan(text, {hash: true, language})
  return text.split('\n')
}

/** Characters after which a `/` starts a regular expression rather than dividing. */
const REGEX_PRECEDERS = new Set(['', '(', ',', '=', ':', '[', '!', '&', '|', '?', '{', '}', ';', '+', '-', '*', '%', '<', '>', '~', '^'])
/** What stands for each nonblank character inside a literal. */
const LITERAL_PLACEHOLDER = '_'
const JS_LIKE = new Set(['TypeScript', 'TSX', 'JavaScript'])
/** The characters that open a string literal, by language; `"'` for the rest. Rust's `'` is a char or a lifetime. */
const QUOTES = {Rust: '"', TypeScript: '"\'`', TSX: '"\'`', JavaScript: '"\'`', Go: '"\'`'}

function scan(text, {slash = false, block = slash, hash = false, language}) {
  const out = []
  const quotes = QUOTES[language] ?? `"'`
  let index = 0
  let last = ''
  const push = character => {
    out.push(character)
    if (!/\s/u.test(character)) last = character
  }
  while (index < text.length) {
    const character = text[index]
    const next = text[index + 1]
    if (slash && character === '/' && next === '/') {
      while (index < text.length && text[index] !== '\n') index += 1
      continue
    }
    if (block && character === '/' && next === '*') {
      index += 2
      while (index < text.length && !(text[index] === '*' && text[index + 1] === '/')) {
        if (text[index] === '\n') out.push('\n')
        index += 1
      }
      index += 2
      continue
    }
    if (hash && character === '#' && (index === 0 || /\s/u.test(text[index - 1]))) {
      while (index < text.length && text[index] !== '\n') index += 1
      continue
    }
    if (language === 'Rust' && character === 'r' && /^r#*"/u.test(text.slice(index, index + 8)) && !/\w/u.test(text[index - 1] ?? '')) {
      const hashes = /^r(#*)"/u.exec(text.slice(index))[1]
      const close = `"${hashes}`
      const end = text.indexOf(close, index + hashes.length + 2)
      index = blankLiteral(text, index, end === -1 ? text.length : end + close.length, out)
      last = '"'
      continue
    }
    if (language === 'Rust' && character === "'") {
      const literal = /^'(?:\\(?:x[0-9a-fA-F]{2}|u\{[0-9a-fA-F]+\}|.)|[^\\'\n])'/u.exec(text.slice(index))
      if (literal) {
        index = blankLiteral(text, index, index + literal[0].length, out)
        last = "'"
        continue
      }
      push(character)
      index += 1
      continue
    }
    if (quotes.includes(character)) {
      index = blankLiteral(text, index, stringEnd(text, index, character, language === 'Rust'), out)
      last = character
      continue
    }
    if (JS_LIKE.has(language) && character === '/' && REGEX_PRECEDERS.has(last)) {
      const end = regexEnd(text, index)
      if (end !== -1) {
        index = blankLiteral(text, index, end, out)
        last = '/'
        continue
      }
    }
    push(character)
    index += 1
  }
  return out.join('').split('\n')
}

/**
 * Where a string literal opened at `start` by `quote` ends: just past its closing quote, or at the line's end for a
 * quote that can't span lines (all but a backtick, and Rust's `"`).
 */
function stringEnd(text, start, quote, multiline) {
  let index = start + 1
  while (index < text.length) {
    const character = text[index]
    if (character === '\\') index += 2
    else if (character === quote) return index + 1
    else if (character === '\n' && quote !== '`' && !multiline) return index
    else index += 1
  }
  return text.length
}

/** Where a regular expression literal opened at `start` ends, or -1 when the `/` doesn't open one on its line. */
function regexEnd(text, start) {
  let index = start + 1
  let inClass = false
  while (index < text.length && text[index] !== '\n') {
    const character = text[index]
    if (character === '\\') index += 2
    else if (character === '[') {
      inClass = true
      index += 1
    } else if (character === ']') {
      inClass = false
      index += 1
    } else if (character === '/' && !inClass) {
      index += 1
      while (/[a-z]/u.test(text[index] ?? '')) index += 1
      return index
    } else index += 1
  }
  return -1
}

/**
 * Copies a literal from `start` to `end` with its quotes and line breaks kept, its blanks kept blank and every other
 * character as a placeholder that is neither a brace nor a comment delimiter, so each nonblank line of a multiline
 * string still counts and nothing inside it opens a comment or a block.
 */
function blankLiteral(text, start, end, out) {
  out.push(text[start])
  for (let index = start + 1; index < end - 1; index += 1) out.push(/\s/u.test(text[index]) ? text[index] : LITERAL_PLACEHOLDER)
  if (end - 1 > start) out.push(text[end - 1])
  return end
}

/** Whether a shaped line counts: anything but blanks is left once comments are removed. */
export const counts = line => line.trim() !== ''
