import {createRequire} from 'node:module'
import path from 'node:path'
import {compareIds} from '../values.js'
import {slash, within} from './model.js'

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

/** What a loaded file exports: the one value it assigned, or each of its named exports. */
function exportedValues(exports: unknown): unknown[] {
  if (typeof exports === 'function') return [exports]
  if (typeof exports === 'object' && exports !== null) return Object.values(exports)
  return []
}

/**
 * The classes each loaded file exports, by where they come from: those CommonJS's module cache holds, and the
 * `esModules` (file to exports) loaded as ES modules. A repository source's classes are the application's, with
 * their file; a file under `node_modules` gives its classes its package.
 */
export function classOrigins(root: string, esModules: Map<string, unknown>): ClassOrigins {
  const application = new Map<unknown, string>()
  const packages = new Map<unknown, string>()
  const cache = createRequire(import.meta.url).cache
  // A source CommonJS loaded exports what it assigned, which an import's namespace only wraps.
  const loaded = new Map<string, unknown>()
  for (const [file, module] of Object.entries(cache)) if (module) loaded.set(file, module.exports)
  for (const [file, exports] of esModules) if (!loaded.has(file)) loaded.set(file, exports)
  for (const [file, exports] of [...loaded].toSorted(([a], [b]) => compareIds(a, b))) {
    const classes = exportedValues(exports).filter(value => typeof value === 'function')
    const owner = packageOf(file)
    if (owner) {
      for (const value of classes) if (!packages.has(value)) packages.set(value, owner)
    } else if (within(root, file)) {
      for (const value of classes) if (!application.has(value)) application.set(value, slash(path.relative(root, file)))
    }
  }
  return {application, packages}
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
  const unpackaged = new Map<string, unknown[]>()
  for (const token of kept) {
    if (typeof token !== 'function' || origins.packages.has(token)) continue
    unpackaged.set(token.name, [...(unpackaged.get(token.name) ?? []), token])
  }
  const ids = new Map<unknown, string>()
  const taken = new Map<string, number>()
  for (const token of kept) {
    if (typeof token !== 'function' || ids.has(token)) continue
    const twins = unpackaged.get(token.name) ?? []
    const base = twins.length > 1 ? `${token.name}@${origins.application.get(token) ?? twins.indexOf(token)}` : named(token)
    const count = (taken.get(base) ?? 0) + 1
    taken.set(base, count)
    ids.set(token, count === 1 ? base : `${base}#${count}`)
  }
  return token => ids.get(token) ?? named(token)
}
