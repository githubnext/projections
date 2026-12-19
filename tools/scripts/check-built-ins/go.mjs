// Reading Go source for the decomposable built-ins check, from text, without a toolchain: imports, declarations,
// references and modules.
import {parent} from './paths.mjs'

/** Go source without comments, string or rune literals (each replaced by a space), so names are found only in code. */
export function goCode(source) {
  return source.replaceAll(/\/\/[^\n]*|\/\*[\s\S]*?\*\/|"(?:\\.|[^"\\\n])*"|\x60[^\x60]*\x60|'(?:\\.|[^'\\\n])+'/gu, ' ')
}

/** A Go file's package name. */
export const goPackage = source => /^package\s+(\w+)/mu.exec(goCode(source))?.[1]

/** A Go file's import paths, read from its import declarations. */
export const goImports = source => goImportNames(source).map(({path}) => path)

/** A Go file's imports, `{name, path}`: `name` is the import's own name (an alias, `.` or `_`), else undefined. */
export function goImportNames(source) {
  const imports = []
  const declarations = source.matchAll(/^import\s+(?:\(([\s\S]*?)^\)|([^\n]*))/gmu)
  for (const [, block, single] of declarations) {
    for (const [, name, path] of (block ?? single).matchAll(/^[ \t]*(?:([\w.]+)[ \t]+)?"([^"]+)"/gmu)) imports.push({name, path})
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

/** The Go import path of a library package directory, or undefined outside a module. */
export function goImportPath(repo, directory) {
  const module = goModule(repo, directory)
  if (!module?.path) return undefined
  return directory === module.directory ? module.path : `${module.path}/${directory.slice(module.directory.length + 1)}`
}
