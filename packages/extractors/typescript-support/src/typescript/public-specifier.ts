// The specifier a consumer imports a dependency's declaration file by: the package's name and the subpath its manifest
// exposes the file at (`exports`, or `types`/`typings` and any path where there's no `exports`), never a path into the
// package. A type package's own name is the package it types (`@types/react` is `react`). Nothing for a file the
// manifest doesn't expose, such as a bundler's internal chunk: no import reaches it. Nor for a package whose manifest the
// compiler didn't read: manifests are read as the compiler read them (`read`), which may be from a checkout that lent
// the revision its `node_modules`, so whether there is one isn't a guess.
import path from 'node:path'

/** A declaration file's extension, and the extensions of the module files it types. */
const DECLARED_AS: readonly (readonly [string, readonly string[]])[] = [
  ['.d.mts', ['.mjs', '.mts']],
  ['.d.cts', ['.cjs', '.cts']],
  ['.d.ts', ['.js', '.ts', '.jsx', '.tsx']],
]

/** A type package's scope, whose packages type the package their name encodes (`@types/scope__name`). */
export const TYPES_SCOPE = '@types/'
/** How a type package's name separates a scoped package's scope from its name. */
const TYPES_SEPARATOR = '__'
const NODE_MODULES = '/node_modules/'

interface Manifest {
  readonly name?: unknown
  readonly exports?: unknown
  readonly types?: unknown
  readonly typings?: unknown
}

/** Every file target a manifest's `exports` value names, through its conditions and fallback arrays. */
function targets(value: unknown): string[] {
  if (typeof value === 'string') return [value]
  if (Array.isArray(value)) return value.flatMap(targets)
  if (value !== null && typeof value === 'object') return Object.values(value).flatMap(targets)
  return []
}

/** `exports` as subpaths, each to its targets: a bare target or condition map is the package's own (`.`). */
function subpaths(exports: unknown): [string, string[]][] {
  if (exports === null || typeof exports !== 'object' || Array.isArray(exports)) return [['.', targets(exports)]]
  const entries = Object.entries(exports)
  if (!entries.every(([key]) => key.startsWith('.'))) return [['.', targets(exports)]]
  return entries.map(([key, value]) => [key, targets(value)])
}

/** Whether a manifest target (`./dist/index.js`, `./*.d.ts`) names the declaration file `file`, relative to its package. */
function matches(target: string, file: string): string | undefined {
  const declared = DECLARED_AS.find(([extension]) => file.endsWith(extension))
  const forms = [file, ...(declared ? declared[1].map(extension => `${file.slice(0, -declared[0].length)}${extension}`) : [])]
  const normalized = target.replace(/^\.\//u, '')
  if (!normalized.includes('*')) return forms.includes(normalized) ? '' : undefined
  const [before = '', after = ''] = normalized.split('*')
  const form = forms.find(item => item.startsWith(before) && item.endsWith(after) && item.length >= before.length + after.length)
  return form?.slice(before.length, form.length - after.length)
}

/** The package that a package named `name` publishes types for: itself, or the one a type package types. */
export function typedPackage(name: string): string {
  if (!name.startsWith(TYPES_SCOPE)) return name
  const typed = name.slice(TYPES_SCOPE.length)
  const [scope, rest] = typed.split(TYPES_SEPARATOR)
  if (rest === undefined) return typed
  else return `@${scope}/${rest}`
}

/** The subpath (`.`, `./shared`) a manifest exposes a file at, relative to its package. */
function subpathOf(manifest: Manifest | undefined, relative: string): string | undefined {
  if (manifest?.exports !== undefined) {
    for (const [subpath, files] of subpaths(manifest.exports)) {
      for (const target of files) {
        const star = matches(target, relative)
        if (star !== undefined) return subpath.replaceAll('*', () => star)
      }
    }
    return undefined
  }
  const entry = [manifest?.types, manifest?.typings].find(item => typeof item === 'string')
  if (typeof entry === 'string' && matches(entry, relative) !== undefined) return '.'
  if (relative === 'index.d.ts') return '.'
  // Without `exports`, any file is imported by its path, without the extension a declaration file adds.
  const declared = DECLARED_AS.find(([extension]) => relative.endsWith(extension))
  return `./${declared ? relative.slice(0, -declared[0].length) : relative}`
}

/** A file's path with `/` between its directories, on every platform. */
const slashed = (fileName: string): string => fileName.split(path.sep).join('/')

/** Whether a file is a dependency's: inside a `node_modules`. */
export const dependency = (fileName: string): boolean => slashed(fileName).includes(NODE_MODULES)

export class PublicSpecifiers {
  readonly #manifests = new Map<string, Manifest | undefined>()
  readonly #read: (fileName: string) => string | undefined

  /** `read` gives a file's text as the compiler read it, or nothing for one it didn't. */
  constructor(read: (fileName: string) => string | undefined) {
    this.#read = read
  }

  /** How a consumer imports the dependency's declaration file `fileName`; nothing where it isn't a dependency's or isn't exposed. */
  of(fileName: string): string | undefined {
    const file = slashed(fileName)
    const at = file.lastIndexOf(NODE_MODULES)
    if (at < 0) return undefined
    const inside = file.slice(at + NODE_MODULES.length).split('/')
    const length = inside[0]?.startsWith('@') === true ? 2 : 1
    const root = file.slice(0, at + NODE_MODULES.length) + inside.slice(0, length).join('/')
    const relative = inside.slice(length).join('/')
    const manifest = this.#manifest(root)
    if (manifest === undefined) return undefined
    const own = typeof manifest.name === 'string' ? manifest.name : inside.slice(0, length).join('/')
    const name = typedPackage(own)
    const subpath = subpathOf(manifest, relative)
    if (subpath === undefined) return undefined
    else if (subpath === '.') return name
    else return `${name}${subpath.slice(1)}`
  }

  #manifest(root: string): Manifest | undefined {
    if (this.#manifests.has(root)) return this.#manifests.get(root)
    const text = this.#read(path.join(root, 'package.json'))
    let manifest: Manifest | undefined
    try {
      const parsed: unknown = text === undefined ? undefined : JSON.parse(text)
      manifest = parsed !== null && typeof parsed === 'object' ? parsed : undefined
    } catch {
      manifest = undefined
    }
    this.#manifests.set(root, manifest)
    return manifest
  }
}
