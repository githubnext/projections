// For check-error-text.mjs: where a file's code is, so a read of words in a comment or inside a string (an example in
// documentation, say) isn't taken for one the code makes. A literal's opening quote counts as code, since a
// comparison's words may be the literal that starts it.
import {Reader} from './error-text-rust.mjs'
import {lineEnd} from './error-text-literals.mjs'
import {scriptCode} from './error-text-script.mjs'

const scripts = /\.[cm]?[jt]sx?$/u
const jsxFiles = /\.[jt]sx$/u
const rust = /\.rs$/u

/** Whether each index of `source` (Rust) is code, a literal's opening quote included. */
function rustCode(source) {
  const code = new Uint8Array(source.length)
  new Reader().read(source, 0, (character, index) => {
    code[index] = 1
    return false
  })
  // Backward, so each opening sees the mask as the reader left it: a quote marked here makes no `r` after it code.
  for (let index = source.length - 1; index >= 0; index -= 1) {
    if (!code[index] && (index === 0 || code[index - 1]) && /["'rb]/u.test(source[index])) code[index] = 1
  }
  return code
}

/**
 * Whether each index of `source` (workflow YAML or shell) is code: not a comment (`#` at a line's start or after a
 * space, outside quotes) nor inside a quoted string, whose opening quote is code, line by line.
 */
function shellCode(source) {
  const code = new Uint8Array(source.length)
  let quote
  for (let index = 0; index < source.length; index += 1) {
    const character = source[index]
    if (character === '\n') quote = undefined
    else if (quote) {
      if (character === '\\' && quote === '"') index += 1
      else if (character === quote) quote = undefined
      continue
    } else if (character === '#' && (index === 0 || /\s/u.test(source[index - 1]))) {
      index = lineEnd(source, index) - 1
      continue
    } else if (character === '"' || character === "'") quote = character
    code[index] = 1
  }
  return code
}

/** Whether a read starting at an index of `source`, the file at `path`, is in its code. */
export function inCode(path, source) {
  let code
  if (scripts.test(path)) code = scriptCode(source, jsxFiles.test(path))
  else if (rust.test(path)) code = rustCode(source)
  else code = shellCode(source)
  return index => code[index] === 1
}
