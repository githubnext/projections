// Code breakdown, part of extract.mjs: the lines of a Rust file's inline test modules and `verus!` blocks, found by
// their braces in its shaped lines (`codeShape`), so a brace in a string or a comment never closes one.

/** The line indexes from `start` to the line that closes the first `{` at or after it, by brace depth. */
function braceSpan(lines, start, from = 0) {
  let depth = 0
  let opened = false
  for (let index = start; index < lines.length; index += 1) {
    const line = index === start ? lines[index].slice(from) : lines[index]
    for (const character of line) {
      if (character === '{') {
        depth += 1
        opened = true
      } else if (character === '}') depth -= 1
    }
    if (opened && depth <= 0) return {start, end: index}
  }
  return {start, end: lines.length - 1}
}

const CFG_TEST = /^\s*#\[cfg\((?:all\()?test\b/u
const ATTRIBUTE_OR_BLANK = /^\s*(?:#\[.*)?$/u
const INLINE_MODULE = /^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+\s*\{/u

/** The shaped Rust lines (`codeShape`) of each `#[cfg(test)] mod … { }` block: tests inside a product file. */
export function rustTestLines(lines) {
  const found = new Set()
  for (let index = 0; index < lines.length; index += 1) {
    if (!CFG_TEST.test(lines[index])) continue
    let cursor = index + 1
    while (cursor < lines.length && ATTRIBUTE_OR_BLANK.test(lines[cursor])) cursor += 1
    if (cursor >= lines.length || !INLINE_MODULE.test(lines[cursor])) continue
    const {end} = braceSpan(lines, cursor)
    for (let line = index; line <= end; line += 1) found.add(line)
    index = end
  }
  return found
}

const VERUS_BLOCK = /\bverus!\s*\{/u

/** The shaped Rust lines (`codeShape`) inside each `verus! { }` block. */
export function verusLines(lines) {
  const found = new Set()
  for (let index = 0; index < lines.length; index += 1) {
    const match = VERUS_BLOCK.exec(lines[index])
    if (!match) continue
    const {end} = braceSpan(lines, index, match.index)
    for (let line = index; line <= end; line += 1) found.add(line)
    index = end
  }
  return found
}
