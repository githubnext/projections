// Reading Rust source and Cargo manifests for the built-ins check, from text, without a toolchain.
import {normalize, parent} from './paths.mjs'

/** The Rust crate that holds `file`: its directory and manifest text, or undefined. */
export function rustCrate(repo, file) {
  for (let at = parent(file); at; at = parent(at)) {
    const manifest = repo.read(`${at}/Cargo.toml`)
    if (manifest !== undefined) return {directory: at, manifest}
  }
  return undefined
}

/** A Cargo manifest's tables, by header (`dependencies`, `target.'cfg(unix)'.dependencies`), each its lines. */
function cargoTables(manifest) {
  const tables = []
  let current = {header: '', lines: []}
  for (const line of manifest.split('\n')) {
    const [, header] = /^\s*\[([^\]]+)\]\s*(?:#.*)?$/u.exec(line) ?? []
    if (header) {
      tables.push(current)
      current = {header: header.trim(), lines: []}
    } else current.lines.push(line)
  }
  return [...tables, current]
}

/** The dependency tables that build the crate's own code: `dependencies` and `build-dependencies`, per target too. */
const production = /^(?:target\.(?:'[^']*'|"[^"]*"|[^.]+)\.)?(?:build-)?dependencies(?:\.([\w-]+))?$/u

/**
 * A Cargo manifest's production dependencies with a `path`, as repository-relative directories: inline
 * (`x = {path = "../x"}`), as their own table (`[dependencies.x]`), per target, and inherited from the workspace
 * (`x = {workspace = true}`, resolved through `workspace`, the root manifest's text). Dev-dependencies aside.
 */
export function rustPathDependencies(directory, manifest, workspace = '') {
  const inherited = new Map()
  for (const table of cargoTables(workspace)) {
    if (table.header !== 'workspace.dependencies') continue
    for (const line of table.lines) {
      const [, name, path] = /^([\w-]+)\s*=\s*\{[^}\n]*\bpath\s*=\s*"([^"]+)"/u.exec(line) ?? []
      if (name) inherited.set(name, normalize(path))
    }
  }
  const out = []
  for (const table of cargoTables(manifest)) {
    const [matched, own] = production.exec(table.header) ?? []
    if (!matched) continue
    const text = table.lines.join('\n')
    if (own) {
      const [, path] = /^path\s*=\s*"([^"]+)"/mu.exec(text) ?? []
      if (path) out.push(normalize(`${directory}/${path}`))
      else if (/^workspace\s*=\s*true/mu.test(text) && inherited.has(own)) out.push(inherited.get(own))
      continue
    }
    for (const line of table.lines) {
      const [, name, body] = /^([\w-]+)\s*=\s*\{([^}\n]*)\}/u.exec(line) ?? []
      if (!name) continue
      const [, path] = /\bpath\s*=\s*"([^"]+)"/u.exec(body) ?? []
      if (path) out.push(normalize(`${directory}/${path}`))
      else if (/\bworkspace\s*=\s*true/u.test(body) && inherited.has(name)) out.push(inherited.get(name))
    }
  }
  return out
}

/** The end of the Rust item starting at `start`: past its `;`, or its braces' match, whichever comes first. */
export function rustItemEnd(source, start) {
  const semicolon = source.indexOf(';', start)
  const brace = source.indexOf('{', start)
  if (brace < 0 || (semicolon >= 0 && semicolon < brace)) return semicolon < 0 ? source.length : semicolon + 1
  let depth = 0
  for (let at = brace; at < source.length; at++) {
    if (source[at] === '{') depth++
    else if (source[at] === '}' && --depth === 0) return at + 1
  }
  return source.length
}

/** A Rust comment, string literal or char literal, matched left to right so a `//` in a string or a `{` in a char is neither. */
export const rustLexeme =
  /\/\/[^\n]*|\/\*[\s\S]*?\*\/|r(#*)"[\s\S]*?"\1|b?"(?:\\[\s\S]|[^"\\])*"|b?'(?:\\(?:x[0-9a-fA-F]{2}|u\{[0-9a-fA-F]+\}|.)|[^'\\\n])'/gu

/** A Rust file's code without comments, each string and char literal emptied (`""`): its test-only items kept. */
export function rustSource(source) {
  return source.replaceAll(rustLexeme, token => (token.startsWith('/') ? ' ' : '""'))
}

/** A Rust file's code without its test-only items (each `#[cfg(test)]` item: a `use`, a module, a function) or comments. */
export function rustCode(source) {
  let code = rustSource(source)
  for (let at = code.search(/#\[cfg\(test\)\]/u); at >= 0; at = code.search(/#\[cfg\(test\)\]/u)) {
    let item = at + '#[cfg(test)]'.length
    // Further attributes belong to the same item.
    for (let next = /^\s*#\[[^\]]*\]/u.exec(code.slice(item)); next; next = /^\s*#\[[^\]]*\]/u.exec(code.slice(item))) {
      item += next[0].length
    }
    code = code.slice(0, at) + code.slice(rustItemEnd(code, item))
  }
  return code
}

/** The modules a Rust file declares outside its tests (`mod detail;`, or inline `mod detail { … }`): private code inside the entry. */
export const rustModules = source =>
  [...rustCode(source).matchAll(/^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)\s*[;{]/gmu)].map(([, name]) => name)
