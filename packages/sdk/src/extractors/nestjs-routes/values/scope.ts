// What a name means in a module: a `const`, an enum's member, or what an import binds, followed to the module that
// exports it through its export lists and re-exports.
import {MAX_REFERENCES} from '../constants.ts'
import type {Scanned} from '../scan.ts'
import type {Values} from '../values.ts'

/** The lookups a value's reading is in the middle of or has made, each a module and what it looks up there. */
export type Seen = Set<string>

/** What a lookup of `names` in a module looks up, inside the enum `within` when it is in a member's initializer. */
export function lookup(names: readonly string[], within: string | undefined): string {
  const joined = names.join('.')
  return within === undefined ? joined : `${within} ${joined}`
}

/** A lookup's key in `Seen`: its module and what it looks up there. */
export const seenKey = (file: string, looked: string) => `${file}\0${looked}`

/** `first` before `rest`. */
const prepended = (first: string, rest: readonly string[]) => [first, ...rest]

/**
 * The initializer of the member `name` of the enum `declared` in `module` (merged declarations included), when it has
 * that member: `{value: undefined}` for one without an initializer.
 */
function member(module: Scanned, declared: string, name: string): {readonly value: string | undefined} | undefined {
  for (const candidate of module.enums) {
    if (candidate.name !== declared) continue
    const found = candidate.members.find(([each]) => each === name)
    if (found) return {value: found[1]}
  }
  return undefined
}

/**
 * The value `names` has in `file`'s own scope: a sibling member of the enum `within`, a `const`, an enum's member, or
 * what an import binds.
 */
export function local(
  values: Values,
  file: string,
  names: readonly string[],
  within: string | undefined,
  depth: number,
  seen: Seen,
): string | undefined {
  const key = seenKey(file, lookup(names, within))
  if (depth > MAX_REFERENCES || seen.has(key)) return undefined
  seen.add(key)
  values.reached(depth)
  const module = values.module(file)
  const [first, ...rest] = names
  if (!module || first === undefined) return undefined
  const sibling = within !== undefined && !rest.length ? member(module, within, first) : undefined
  if (sibling) return sibling.value === undefined ? undefined : values.evaluate(file, sibling.value, within, depth + 1, seen)
  // An enum before a namespace it merges with (`enum Paths` and `namespace Paths`), whose own exports aren't read.
  if (module.enums.some(declared => declared.name === first)) {
    if (rest.length !== 1) return undefined
    const value = member(module, first, rest[0]!)?.value
    return value === undefined ? undefined : values.evaluate(file, value, first, depth + 1, seen)
  }
  const constant = module.constants.find(declared => declared.name === first)
  if (constant) {
    return constant.value === undefined || rest.length ? undefined : values.evaluate(file, constant.value, undefined, depth + 1, seen)
  }
  const imported = module.imports.find(each => each.local === first)
  const target = imported && values.resolve(file, imported.source)
  if (!imported || target === undefined || imported.imported === 'default') return undefined
  else if (imported.imported === '*') return exported(values, target, rest, depth + 1, seen)
  else return exported(values, target, prepended(imported.imported, rest), depth + 1, seen)
}

/**
 * The value of what the module `path` exports as `names`: through its export lists and re-exports, its own
 * declarations, then each module it re-exports everything from.
 */
function exported(values: Values, path: string, names: readonly string[], depth: number, seen: Seen): string | undefined {
  const [first, ...rest] = names
  if (first === undefined) return undefined
  const key = seenKey(path, `export ${names.join('.')}`)
  if (depth > MAX_REFERENCES || seen.has(key)) return undefined
  seen.add(key)
  values.reached(depth)
  const module = values.module(path)
  if (!module) return undefined
  const named = module.exports.find(each => each.exported === first)
  if (named?.source === undefined && named) return local(values, path, prepended(named.local, rest), undefined, depth + 1, seen)
  else if (named?.source !== undefined) {
    const target = values.resolve(path, named.source)
    const next = named.local === '*' ? rest : prepended(named.local, rest)
    return target === undefined ? undefined : exported(values, target, next, depth + 1, seen)
  }
  // Only an exported declaration is the module's export: a private one never hides what it re-exports.
  const declared =
    module.constants.some(constant => constant.exported && constant.name === first) ||
    module.enums.some(declaredEnum => declaredEnum.exported && declaredEnum.name === first)
  if (declared) return local(values, path, names, undefined, depth + 1, seen)
  for (const everything of module.exports) {
    if (everything.exported !== '*' || everything.source === undefined) continue
    const target = values.resolve(path, everything.source)
    const value = target === undefined ? undefined : exported(values, target, names, depth + 1, seen)
    if (value !== undefined) return value
  }
  return undefined
}
