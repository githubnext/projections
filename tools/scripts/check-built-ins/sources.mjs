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

/** The package-scope names a gofmt-formatted Go file declares (functions, types, variables and constants, not methods). */
export function goDeclarations(source) {
  const names = []
  let block
  for (const line of goCode(source).split('\n')) {
    if (block) {
      if (/^\)/u.test(line)) block = undefined
      else {
        const [, name] = /^\t(\w+)/u.exec(line) ?? []
        if (name && name !== '_') names.push(name)
      }
      continue
    }
    const grouped = /^(?:var|const|type)\s+\($/u.test(line.trimEnd())
    if (grouped) {
      block = true
      continue
    }
    const [, name] = /^(?:func|type|var|const)\s+(\w+)/u.exec(line) ?? []
    if (name && name !== '_' && name !== 'init' && name !== 'main') names.push(name)
  }
  return names
}

/** Whether a Go file's code refers to `name` other than as a selector (`x.name`) or a field key. */
export function goRefers(source, name) {
  return new RegExp(`(?<![.\\w])${name}(?!\\w)`, 'u').test(goCode(source))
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

/** A Cargo manifest's `[dependencies]` with a `path`, as repository-relative directories (dev-dependencies aside). */
export function rustPathDependencies(directory, manifest) {
  const section = /^\[dependencies\]\n([\s\S]*?)(?=^\[|(?![\s\S]))/mu.exec(manifest)?.[1] ?? ''
  return [...section.matchAll(/^[\w-]+\s*=\s*\{[^}\n]*\bpath\s*=\s*"([^"]+)"/gmu)].map(([, path]) => normalize(`${directory}/${path}`))
}

/** A Rust file's code before its tests (`#[cfg(test)]`), without comments. */
export function rustCode(source) {
  const tests = source.search(/^\s*#\[cfg\(test\)\]/mu)
  return (tests < 0 ? source : source.slice(0, tests)).replaceAll(/\/\/[^\n]*|\/\*[\s\S]*?\*\//gu, ' ')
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

/** Lines of code in an entry file: not blank, not only a comment, and (in Rust) before its tests. */
export function codeLines(path, source) {
  const text = path.endsWith('.rs') ? rustCode(source) : source.replaceAll(/\/\*[\s\S]*?\*\//gu, ' ')
  return text.split('\n').filter(line => line.trim() && !/^\s*\/\//u.test(line)).length
}
