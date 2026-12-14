// Functions in Go and Rust code read as text, for the conformance check (conformance.mjs): where each body is, and
// which functions a file's tests reach. The code has its comments and literals removed, so brackets are code.

export const escape = text => text.replaceAll(/[.*+?^${}()|[\]\\]/gu, '\\$&')

/** A reference to `name` itself, not a member (`x.name`) or a path segment (`x::name`). */
export const bare = name => new RegExp(`(?<![.:\\w])${escape(name)}(?!\\w)`, 'u')

/** The index just past the bracket that closes the one at `open`, counting (), [] and {}. */
export function closing(code, open) {
  let depth = 0
  for (let at = open; at < code.length; at++) {
    if ('([{'.includes(code[at])) depth++
    else if (')]}'.includes(code[at]) && --depth === 0) return at + 1
  }
  return code.length
}

/** The `[start, end)` of the body of a function whose signature continues at `from`: its first `{` outside brackets. */
function bodyAt(code, from) {
  for (let at = from; at < code.length; at++) {
    if (code[at] === '{') return [at, closing(code, at)]
    if ('(['.includes(code[at])) at = closing(code, at) - 1
    if (code[at] === ';') return [at, at]
  }
  return [code.length, code.length]
}

/** A function found by `match` at `from`: `{name, body, text}`, `text` its signature and body together. */
export function functionAt(code, match, name, from) {
  const [start, end] = bodyAt(code, from)
  return {name, body: code.slice(start, end), text: code.slice(match.index, end)}
}

/**
 * The functions `roots` reach: each root, and each function a reached body refers to by name, transitively, unless
 * `shadows(text, name)` says the referring function declares that name itself (a closure of the same name).
 */
export function reachable(functions, roots, shadows) {
  const live = new Set(roots)
  const queue = [...roots]
  while (queue.length) {
    const {body, text} = queue.pop()
    for (const other of functions) {
      if (live.has(other) || !bare(other.name).test(body) || shadows(text, other.name)) continue
      live.add(other)
      queue.push(other)
    }
  }
  return [...live]
}
