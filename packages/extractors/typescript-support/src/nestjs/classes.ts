import {createRequire} from 'node:module'
import path from 'node:path'
import {compareIds} from '../values.js'
import {slash, within, type NestModule} from './model.js'

/** A class token: a constructor, known here by its name. */
interface ClassToken {
  name: string
}

/** Where a class comes from: the repository source that defines it, or the package it was loaded from. */
export interface ClassOrigins {
  /** Classes exported by repository sources (not packages), with the file that defines them. */
  application: Map<unknown, string>
  /** Classes exported by files under `node_modules`, with their package's name. */
  packages: Map<unknown, string>
  /** The loaded files whose exports couldn't be listed (a proxy that throws, say), as {@link displayed} names them. */
  unread: string[]
}

/** The package a file under `node_modules` belongs to (`@scope/name` or `name`), from its innermost `node_modules`. */
export function packageOf(file: string): string | undefined {
  const segments = slash(file).split('/')
  const at = segments.lastIndexOf('node_modules')
  if (at === -1) return undefined
  const [first, second] = segments.slice(at + 1)
  if (!first) return undefined
  if (first.startsWith('@')) return second ? `${first}/${second}` : undefined
  return first
}

/**
 * What a loaded file exports: the one value it assigned, or each of its named exports that is a data property. An
 * accessor is never read: a getter runs the module's code, which may throw on an object that was never meant to be
 * read bare (Express 5's `request.query` on its request prototype).
 */
function exportedValues(exports: unknown): unknown[] {
  if (typeof exports === 'function') return [exports]
  if (typeof exports !== 'object' || exports === null) return []
  const descriptors: PropertyDescriptor[] = Object.values(Object.getOwnPropertyDescriptors(exports))
  return descriptors.flatMap((descriptor): unknown[] => ('value' in descriptor ? [descriptor.value as unknown] : []))
}

/** A loaded file as metadata names it: repository-relative, or from its innermost `node_modules`. */
function displayed(root: string, file: string): string {
  const segments = slash(file).split('/')
  const at = segments.lastIndexOf('node_modules')
  return at === -1 ? slash(path.relative(root, file)) : segments.slice(at).join('/')
}

/** The files a CommonJS module loaded, directly or through the files it loaded. */
function descendants(cache: NodeJS.Dict<NodeJS.Module>, file: string): Set<string> {
  const found = new Set<string>()
  const pending = [...(cache[file]?.children ?? [])]
  for (let next = pending.pop(); next; next = pending.pop()) {
    if (found.has(next.filename)) continue
    found.add(next.filename)
    pending.push(...next.children)
  }
  return found
}

/**
 * The file that defines a class several package files export: not one that only re-exports it from another of them
 * (a file whose loaded files include another exporter), so loading a package that re-exports a class never moves it
 * to that package. The first by path among those left, or among all when CommonJS can't tell (ES modules).
 */
function definingFile(cache: NodeJS.Dict<NodeJS.Module>, files: string[]): string | undefined {
  const defining = files.find(file => {
    const loaded = descendants(cache, file)
    return !files.some(other => other !== file && loaded.has(other))
  })
  return defining ?? files[0]
}

/**
 * The classes each loaded file exports, by where they come from: those CommonJS's module cache holds, and the
 * `esModules` (file to exports) loaded as ES modules. A repository source's classes are the application's, with
 * their file; a file under `node_modules` gives its classes its package (see {@link definingFile}).
 */
export function classOrigins(root: string, esModules: Map<string, unknown>): ClassOrigins {
  const application = new Map<unknown, string>()
  const exporters = new Map<unknown, string[]>()
  const cache = createRequire(import.meta.url).cache
  // A source CommonJS loaded exports what it assigned, which an import's namespace only wraps.
  const loaded = new Map<string, unknown>()
  for (const [file, module] of Object.entries(cache)) if (module) loaded.set(file, module.exports)
  for (const [file, exports] of esModules) if (!loaded.has(file)) loaded.set(file, exports)
  const unread: string[] = []
  for (const [file, exports] of [...loaded].toSorted(([a], [b]) => compareIds(a, b))) {
    let values: unknown[]
    try {
      values = exportedValues(exports)
    } catch {
      // One module's odd exports never sink the extraction: its classes are just unknown.
      unread.push(displayed(root, file))
      continue
    }
    const classes = values.filter(value => typeof value === 'function')
    if (packageOf(file)) {
      for (const value of classes) exporters.set(value, [...(exporters.get(value) ?? []), file])
    } else if (within(root, file)) {
      for (const value of classes) if (!application.has(value)) application.set(value, slash(path.relative(root, file)))
    }
  }
  const packages = new Map<unknown, string>()
  for (const [value, files] of exporters) {
    const owner = packageOf(definingFile(cache, files) ?? '')
    if (owner) packages.set(value, owner)
  }
  return {application, packages, unread}
}

/**
 * The origins, with the classes a package's module registers but doesn't export (a module-private provider): the
 * module's package. Those are a package's classes as much as the ones it exports.
 */
export function withRegisteredClasses(origins: ClassOrigins, modules: NestModule[]): ClassOrigins {
  const packages = new Map(origins.packages)
  for (const module of modules) {
    const owner = origins.packages.get(module.metatype)
    if (!owner) continue
    for (const wrapper of [...module.providers.values(), ...module.controllers.values()]) {
      for (const value of [wrapper.token, wrapper.metatype]) {
        if (typeof value === 'function' && !packages.has(value) && !origins.application.has(value)) packages.set(value, owner)
      }
    }
  }
  return {application: origins.application, packages, unread: origins.unread}
}

/**
 * A class token's identity, as the extraction's kept registrations decide it:
 *
 * - a package's class (loaded from `node_modules`) always carries its package, `Name@<package>`
 *   (`ApiKeyController@@acme/api`), so it never shares an ID with an application class and doesn't change when the
 *   package moves files around;
 * - any other class is its bare name, unless another kept class without a package has the same name: then each
 *   carries its defining file, `Name@<file>` (its position among them when its file is unknown);
 * - classes the extraction drops (a library module's, under `include: application`) never count as a collision, so
 *   a dependency that adds a same-named class doesn't rename the application's own.
 *
 * Two kept classes that still share an ID (the same package installed twice) are numbered `#2`, `#3` in order.
 */
export function classIdentities(kept: unknown[], origins: ClassOrigins): (token: ClassToken) => string {
  const named = (token: ClassToken): string => {
    const owner = origins.packages.get(token)
    return owner ? `${token.name}@${owner}` : token.name
  }
  // Each class once, however many modules register it.
  const classes = [...new Set(kept)].filter((token): token is ClassToken => typeof token === 'function')
  const unpackaged = new Map<string, ClassToken[]>()
  for (const token of classes) {
    if (origins.packages.has(token)) continue
    unpackaged.set(token.name, [...(unpackaged.get(token.name) ?? []), token])
  }
  const ids = new Map<unknown, string>()
  const taken = new Map<string, number>()
  for (const token of classes) {
    // A package's class carries its package, never a file: only unpackaged classes are each other's twins.
    const twins = origins.packages.has(token) ? [] : (unpackaged.get(token.name) ?? [])
    const base = twins.length > 1 ? `${token.name}@${origins.application.get(token) ?? twins.indexOf(token)}` : named(token)
    const count = (taken.get(base) ?? 0) + 1
    taken.set(base, count)
    ids.set(token, count === 1 ? base : `${base}#${count}`)
  }
  return token => ids.get(token) ?? named(token)
}
