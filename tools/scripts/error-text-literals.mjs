// For error-text-script.mjs and error-text-code.mjs: where a script's comments and literals end.

/** The index of the newline ending the line `index` is on, or the source's end. */
export function lineEnd(source, index) {
  const end = source.indexOf('\n', index)
  return end < 0 ? source.length : end
}

/** The index after the block comment starting at `index`. */
export function blockEnd(source, index) {
  const end = source.indexOf('*/', index + 2)
  return end < 0 ? source.length : end + 2
}

/** The index after the string literal starting at `index` (its opening quote marked as code). */
export function quoted(source, index, code) {
  const quote = source[index]
  code[index] = 1
  let at = index + 1
  while (at < source.length && source[at] !== quote && source[at] !== '\n') at += source[at] === '\\' ? 2 : 1
  return at + 1
}

/** The index after the regular expression literal starting at `index`: its closing `/`, outside a class, and flags. */
export function regexEnd(source, index) {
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
