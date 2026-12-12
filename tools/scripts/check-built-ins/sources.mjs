// Readers of Go, Rust, TypeScript and JavaScript source for the decomposable built-ins check (../check-built-ins.mjs):
// imports, declarations and code, from text, without a toolchain.

// A repository is `{read(path), list(directory)}`: a file's text, or undefined; a directory's file
// names (not subdirectories), or undefined. Paths are repository-relative and '/'-separated.

export const parent = path => (path.includes('/') ? path.slice(0, path.lastIndexOf('/')) : '')

/** `path` with `.` and `..` segments resolved. */
export function normalize(path) {
  const parts = []
  for (const part of path.split('/')) {
    if (part === '..') parts.pop()
    else if (part && part !== '.') parts.push(part)
  }
  return parts.join('/')
}

/** Go source without comments, string or rune literals (each replaced by a space), so names are found only in code. */
export function goCode(source) {
  return source.replaceAll(/\/\/[^\n]*|\/\*[\s\S]*?\*\/|"(?:\\.|[^"\\\n])*"|\x60[^\x60]*\x60|'(?:\\.|[^'\\\n])+'/gu, ' ')
}

/** A Go file's package name. */
export const goPackage = source => /^package\s+(\w+)/mu.exec(goCode(source))?.[1]

/** A Go file's import paths, read from its import declarations. */
export function goImports(source) {
  const imports = []
  const declarations = source.matchAll(/^import\s+(?:\(([\s\S]*?)^\)|([^\n]*))/gmu)
  for (const [, block, single] of declarations) {
    for (const [, path] of (block ?? single).matchAll(/"([^"]+)"/gu)) imports.push(path)
  }
  return imports
}

/** The names before a Go spec's type or value: `a, b` in `var a, b = 1, 2`, `a` in `a int`. */
function specNames(spec) {
  const names = []
  for (const part of spec.split('=')[0].trim().split(',')) {
    const [name = '', type] = part.trim().split(' ')
    if (/^\w+$/u.test(name)) names.push(name)
    // A type follows the last name.
    if (type !== undefined) break
  }
  return names
}

/** The package-scope names a gofmt-formatted Go file declares (functions, types, variables and constants, not methods). */
export function goDeclarations(source) {
  const names = []
  const keep = name => name !== '_' && name !== 'init' && name !== 'main'
  let block
  for (const line of goCode(source).split('\n')) {
    if (block) {
      if (/^\)/u.test(line)) block = undefined
      else if (/^\t\w/u.test(line)) names.push(...specNames(line).filter(keep))
      continue
    }
    if (/^(?:var|const|type)\s+\($/u.test(line.trimEnd())) {
      block = true
      continue
    }
    const [, keyword, rest] = /^(func|type|var|const) (.*)$/u.exec(line) ?? []
    if (keyword === 'func' || keyword === 'type') {
      const [, name] = /^(\w+)/u.exec(rest) ?? []
      if (name && keep(name)) names.push(name)
    } else if (keyword) names.push(...specNames(rest).filter(keep))
  }
  return names
}

/** The index of the `{` that opens the composite literal `at` is directly inside, or -1. */
function enclosingBrace(code, at) {
  let depth = 0
  for (let index = at - 1; index >= 0; index--) {
    const character = code[index]
    if (character === '}' || character === ')' || character === ']') depth++
    else if (character === '(' || character === '[') {
      if (depth === 0) return -1
      depth--
    } else if (character === '{') {
      if (depth === 0) return index
      depth--
    }
  }
  return -1
}

/** The element type of a slice, array or map type (`[]T`, `[2]T`, `map[K]T`): what follows its closing `]`. */
function elementType(type) {
  let depth = 0
  for (let index = 0; index < type.length; index++) {
    if (type[index] === '[') depth++
    else if (type[index] === ']' && --depth === 0) return type.slice(index + 1)
  }
  return ''
}

/** The type of the composite literal opened by the `{` at `brace`, its elided type resolved from the enclosing one. */
function literalType(code, brace) {
  const before = code.slice(0, brace).trimEnd()
  const [type = ''] = /[\w.[\]*]+$/u.exec(before) ?? []
  if (type) return type
  if (!before.endsWith('{') && !before.endsWith(',')) return ''
  const outer = enclosingBrace(code, before.length)
  return outer < 0 ? '' : elementType(literalType(code, outer)).replace(/^\*/u, '')
}

/**
 * Whether `at` in Go `code` is a struct literal's field key: the name follows `{` or `,` directly inside a composite
 * literal whose type (its elided type resolved) isn't a map, slice or array (`Options{Limit: 1}`), where a key names
 * the type's field. A map's key, a `case` and a label are references.
 */
function fieldKey(code, at) {
  const before = code.slice(0, at).trimEnd()
  if (!before.endsWith('{') && !before.endsWith(',')) return false
  const brace = enclosingBrace(code, at)
  if (brace < 0) return false
  const type = literalType(code, brace)
  return type !== '' && !type.startsWith('map[') && !type.startsWith('[')
}

/** Whether a Go file's code refers to `name` other than as a selector (`x.name`) or a struct literal's field key. */
export function goRefers(source, name) {
  const code = goCode(source)
  for (const match of code.matchAll(new RegExp(`(?<![.\\w])${name}(?!\\w)`, 'gu'))) {
    const colon = /^\s*:(?!=)/u.test(code.slice(match.index + name.length))
    if (!colon || !fieldKey(code, match.index)) return true
  }
  return false
}

/** Whether a Go import path is in the standard library: its first element has no dot. */
export const goStandard = path => !path.split('/')[0].includes('.')

/** The directory of the Go module that holds `directory`, and its module path, or undefined. */
export function goModule(repo, directory) {
  for (let at = directory; ; at = parent(at)) {
    const manifest = repo.read(at ? `${at}/go.mod` : 'go.mod')
    if (manifest !== undefined) return {directory: at, path: /^module\s+(\S+)/mu.exec(manifest)?.[1]}
    if (!at) return undefined
  }
}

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
    const [, header] = /^\s*\[([^\]]+)\]\s*$/u.exec(line) ?? []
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
function rustItemEnd(source, start) {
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

/** A Rust file's code without its test-only items (each `#[cfg(test)]` item: a `use`, a module, a function) or comments. */
export function rustCode(source) {
  // Literals first, left to right with comments, so a `//` in a string or a `{` in a char is neither.
  let code = source.replaceAll(
    /\/\/[^\n]*|\/\*[\s\S]*?\*\/|r(#*)"[\s\S]*?"\1|b?"(?:\\[\s\S]|[^"\\])*"|b?'(?:\\(?:x[0-9a-fA-F]{2}|u\{[0-9a-fA-F]+\}|.)|[^'\\\n])'/gu,
    token => (token.startsWith('/') ? ' ' : '""'),
  )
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

/** The modules a Rust file declares outside its tests (`mod detail;`): private code inside the entry. */
export const rustModules = source =>
  [...rustCode(source).matchAll(/^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)\s*;/gmu)].map(([, name]) => name)

/** A TypeScript or JavaScript file's import and re-export specifiers. */
export function scriptImports(source) {
  const code = source.replaceAll(/\/\/[^\n]*|\/\*[\s\S]*?\*\//gu, ' ')
  return [
    ...code.matchAll(/\b(?:import|export)\s[^'"\x60;]*?(?<=[\s}*])from\s*['"]([^'"]+)['"]|\bimport\s*(?:\(\s*)?['"]([^'"]+)['"]/gu),
  ].map(([, from, bare]) => from ?? bare)
}

/** Lines of code in an entry file: not blank, not only a comment, and (in Rust) not test-only. */
export function codeLines(path, source) {
  const text = path.endsWith('.rs') ? rustCode(source) : source.replaceAll(/\/\*[\s\S]*?\*\//gu, ' ')
  return text.split('\n').filter(line => line.trim() && !/^\s*\/\//u.test(line)).length
}
