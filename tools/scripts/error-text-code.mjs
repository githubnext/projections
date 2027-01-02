// For check-error-text.mjs: where a file's code is, so a read of words in a comment or inside a string (an example in
// documentation, say) isn't taken for one the code makes. A literal's opening quote counts as code, since a
// comparison's words may be the literal that starts it.
import {Reader} from './error-text-rust.mjs'

const scripts = /\.[cm]?[jt]sx?$/u
const rust = /\.rs$/u
/** What may come before a regular expression literal in a script, rather than a division. */
const beforeRegex = /(?:^|[(,=:[!&|?{};+\-*%<>~^]|\b(?:return|typeof|case|do|else|in|of|void|yield|await))\s*$/u

/** Whether each index of `source` (a script) is code, as a mask: 1 for code, 0 in a comment or a literal. */
function scriptCode(source) {
  const code = new Uint8Array(source.length)
  scan(source, 0, code, false)
  return code
}

/**
 * Marks the code of `source` from `start` in `code` until its end or, inside a template's `${…}` (`inside`), the brace
 * that closes it; the index after.
 */
function scan(source, start, code, inside) {
  let depth = 0
  let index = start
  while (index < source.length) {
    const character = source[index]
    const pair = source.slice(index, index + 2)
    if (pair === '//') index = lineEnd(source, index)
    else if (pair === '/*') index = blockEnd(source, index)
    else if (character === '"' || character === "'") index = quoted(source, index, code)
    else if (character === '`') index = template(source, index, code)
    else if (character === '/' && beforeRegex.test(source.slice(Math.max(0, index - 12), index))) index = regexEnd(source, index)
    else if (character === '}' && inside && depth === 0) return index + 1
    else {
      if (character === '{') depth += 1
      else if (character === '}') depth -= 1
      code[index] = 1
      index += 1
    }
  }
  return index
}

/** The index of the newline ending the line `index` is on, or the source's end. */
function lineEnd(source, index) {
  const end = source.indexOf('\n', index)
  return end < 0 ? source.length : end
}

/** The index after the block comment starting at `index`. */
function blockEnd(source, index) {
  const end = source.indexOf('*/', index + 2)
  return end < 0 ? source.length : end + 2
}

/** The index after the string literal starting at `index` (its opening quote marked as code). */
function quoted(source, index, code) {
  const quote = source[index]
  code[index] = 1
  let at = index + 1
  while (at < source.length && source[at] !== quote && source[at] !== '\n') at += source[at] === '\\' ? 2 : 1
  return at + 1
}

/** The index after the template literal starting at `index`, its `${…}` marked as the code they are. */
function template(source, index, code) {
  code[index] = 1
  let at = index + 1
  while (at < source.length && source[at] !== '`') {
    if (source[at] === '\\') at += 2
    else if (source.startsWith('${', at)) at = scan(source, at + 2, code, true)
    else at += 1
  }
  return at + 1
}

/** The index after the regular expression literal starting at `index`: its closing `/`, outside a class, and flags. */
function regexEnd(source, index) {
  let at = index + 1
  let inClass = false
  while (at < source.length && source[at] !== '\n') {
    const character = source[at]
    if (character === '\\') at += 1
    else if (character === '[') inClass = true
    else if (character === ']') inClass = false
    else if (character === '/' && !inClass) break
    at += 1
  }
  at += 1
  while (at < source.length && /[a-z]/u.test(source[at])) at += 1
  return at
}

/** Whether each index of `source` (Rust) is code, a literal's opening quote included. */
function rustCode(source) {
  const code = new Uint8Array(source.length)
  new Reader().read(source, 0, (character, index) => {
    code[index] = 1
    return false
  })
  for (let index = 0; index < source.length; index += 1) {
    if (!code[index] && (index === 0 || code[index - 1]) && /["'rb]/u.test(source[index])) code[index] = 1
  }
  return code
}

/** Whether each index of `source` (workflow YAML or shell) is code: all but its lines that are comments. */
function shellCode(source) {
  const code = new Uint8Array(source.length).fill(1)
  for (const comment of source.matchAll(/^[ \t]*#.*$/gmu)) code.fill(0, comment.index, comment.index + comment[0].length)
  return code
}

/** Whether a read starting at an index of `source`, the file at `path`, is in its code. */
export function inCode(path, source) {
  let code
  if (scripts.test(path)) code = scriptCode(source)
  else if (rust.test(path)) code = rustCode(source)
  else code = shellCode(source)
  return index => code[index] === 1
}
