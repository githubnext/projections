// For check-error-text.mjs: where a file's code is, so a read of words in a comment or inside a string (an example in
// documentation, say) isn't taken for one the code makes, and a comment between a read's tokens hides nothing. A
// literal's opening quote counts as code, since a comparison's words may be the literal that starts it.
import {Reader} from './error-text-rust.mjs'
import {scriptCode} from './error-text-script.mjs'
import {shellCode} from './error-text-shell.mjs'
import {workflowCode} from './error-text-workflow.mjs'

const scripts = /\.[cm]?[jt]sx?$/u
const jsxFiles = /\.[jt]sx$/u
const rust = /\.rs$/u
const workflows = /\.ya?ml$/u

/** The masks of `source` (Rust): `code` 1 for code, a literal's opening quote included, and `comments` 1 in a comment. */
function rustCode(source) {
  const code = new Uint8Array(source.length)
  const comments = new Uint8Array(source.length)
  const reader = new Reader()
  reader.read(source, 0, (character, index) => {
    code[index] = 1
    return false
  })
  for (const [start, end] of reader.comments) comments.fill(1, start, end)
  // Backward, so each opening sees the mask as the reader left it: a quote marked here makes no `r` after it code.
  for (let index = source.length - 1; index >= 0; index -= 1) {
    const opens = !code[index] && !comments[index] && (index === 0 || code[index - 1])
    if (opens && /["'rb]/u.test(source[index])) code[index] = 1
  }
  return {code, comments}
}

/** The masks of `source`, the file at `path`, by its language. */
function masks(path, source) {
  if (scripts.test(path)) return scriptCode(source, jsxFiles.test(path))
  else if (rust.test(path)) return rustCode(source)
  else if (workflows.test(path)) return workflowCode(source)
  else return shellCode(source)
}

/**
 * `source`, the file at `path`, as its reads are looked for: `blanked`, with each comment's characters spaces (its
 * newlines kept, so offsets and lines stay) and a workflow's quoted commands decoded, and `isCode`, whether a read
 * starting at an index is in its code.
 */
export function codeOf(path, source) {
  const {code, comments, decoded = source} = masks(path, source)
  // Code unit by code unit, so a character outside the BMP in a comment keeps its length, and offsets stay.
  const units = decoded.split('')
  for (const [index, unit] of units.entries()) if (comments[index] && unit !== '\n') units[index] = ' '
  const blanked = units.join('')
  return {blanked, isCode: index => code[index] === 1}
}
