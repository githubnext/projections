import {compareIds} from '../values.js'
import {classIdentities, type ClassOrigins} from './classes.js'
import {declaredImportsOf} from './metadata.js'
import type {NestModule, Token} from './model.js'

export type TokenIdentities = ReturnType<typeof tokenIdentities>

/**
 * A class name Nest makes up on every boot: `mixin()` renames the class it is given to 21 random hex digits (Nest's
 * `randomStringGenerator`), as `@nestjs/bullmq`'s `registerQueue` does with each queue's options holder.
 */
const RANDOM_NAME = /^[\da-f]{21}$/u
/**
 * A random part of a string token, made up on every boot: Nest's 21 hex digits (a ConfigurableModuleBuilder without a
 * `moduleName` names its options token `CONFIGURABLE_MODULE_OPTIONS[<digits>]`) or a UUID (`@nestjs/config` names an
 * unnamed configuration factory's token `CONFIGURATION(<uuid>)`).
 */
const RANDOM_PART = /(?<![\da-z])(?:[\da-f]{21}|[\da-f]{8}-[\da-f]{4}-[\da-f]{4}-[\da-f]{4}-[\da-f]{12})(?![\da-z])/gu
/** The name a class was declared with, from its source text (`class QueueOptionsHolder {`). */
const DECLARED_CLASS = /^class\s+([\p{ID_Start}$_][\p{ID_Continue}$\u200C\u200D]*)/u

/** Whether a token is a class `mixin()` renamed at random. */
function isMixin(token: unknown): token is (...args: never[]) => unknown {
  return typeof token === 'function' && RANDOM_NAME.test(token.name)
}

/** A class's name; for a {@link isMixin mixin}, the name it was declared with (`<mixin>` when it had none). */
export function className(value: {name: string}): string {
  if (!isMixin(value)) return value.name
  return DECLARED_CLASS.exec(Function.prototype.toString.call(value))?.[1] ?? '<mixin>'
}

/** A module's name: its class's, as {@link className} names it. */
export function moduleName(module: NestModule): string {
  return typeof module.metatype === 'function' ? className(module.metatype) : module.name
}

/** A class's name with the package it comes from, if any (`Name@<package>`), as {@link classIdentities} writes it. */
function packaged(name: string, token: unknown, origins: ClassOrigins): string {
  const owner = origins.packages.get(token)
  return owner ? `${name}@${owner}` : name
}

/** The string token with its random parts (see {@link RANDOM_PART}) replaced, or undefined when it has none. */
function withoutRandomParts(token: unknown, replacement: string): string | undefined {
  if (typeof token !== 'string') return undefined
  const replaced = token.replaceAll(RANDOM_PART, replacement)
  return replaced === token ? undefined : replaced
}

/**
 * Labels and IDs for the tokens Nest makes up on every boot, from what doesn't change: a {@link isMixin mixin} by the
 * name it was declared with (and its package, as {@link classIdentities} names a package's class), a string token with
 * its random part replaced by the name of the first module that registers it
 * (`CONFIGURABLE_MODULE_OPTIONS[QueueModule]`). Several alike in one module are numbered `#1`, `#2` in the order that
 * module registers them, so another configuration of a dynamic module never renumbers this one's.
 */
function generatedTokens(modules: NestModule[], origins: ClassOrigins) {
  const labels = new Map<unknown, string>()
  const ids = new Map<unknown, string>()
  for (const module of modules) {
    const tokens = new Set([...module.providers.values(), ...module.controllers.values()].map(wrapper => wrapper.token))
    const taken = new Set<string>()
    const fresh = new Map<string, unknown[]>()
    for (const token of tokens) {
      const known = ids.get(token)
      if (known !== undefined) {
        taken.add(known)
        continue
      }
      const label = isMixin(token) ? className(token) : withoutRandomParts(token, moduleName(module))
      if (label === undefined) continue
      labels.set(token, label)
      const base = typeof token === 'function' ? `class:${packaged(label, token, origins)}` : `string:${label}`
      fresh.set(base, [...(fresh.get(base) ?? []), token])
    }
    for (const [base, group] of fresh) {
      let count = 0
      for (const token of group) {
        let id = base
        while (taken.has(id) || (group.length > 1 && id === base)) id = `${base}#${++count}`
        taken.add(id)
        ids.set(token, id)
      }
    }
  }
  return {labels, ids}
}

/**
 * Stable token identities: class tokens as {@link classIdentities} names them among the `kept` tokens, string tokens
 * by value and symbol tokens by description; a token Nest makes up on every boot as {@link generatedTokens} names it.
 */
export function tokenIdentities(modules: NestModule[], origins: ClassOrigins, kept: unknown[] = []) {
  const symbols = new Map<string, unknown[]>()
  for (const module of modules) {
    for (const wrapper of [...module.providers.values(), ...module.controllers.values()]) {
      const token = wrapper.token
      if (typeof token === 'symbol') {
        const list = symbols.get(token.description ?? '') ?? []
        if (!list.includes(token)) list.push(token)
        symbols.set(token.description ?? '', list)
      }
    }
  }
  const generated = generatedTokens(modules, origins)
  // A mixin is named apart from other classes, so it never renames one that shares its declared name.
  const classId = classIdentities(
    kept.filter(token => !isMixin(token)),
    origins,
  )
  const tokenLabel = (token: Token): string => {
    const label = generated.labels.get(token)
    if (label !== undefined) return label
    if (typeof token === 'function') return className(token) || '<anonymous class>'
    if (typeof token === 'symbol') return token.toString()
    // A random part of a token no module registers.
    return withoutRandomParts(token, '*') ?? String(token)
  }
  const tokenId = (token: Token): string => {
    const id = generated.ids.get(token)
    if (id !== undefined) return id
    if (isMixin(token)) return `class:${packaged(className(token), token, origins)}`
    if (typeof token === 'function') return `class:${classId(token)}`
    if (typeof token === 'symbol') {
      const list = symbols.get(token.description ?? '') ?? [token]
      return `symbol:${token.description ?? ''}${list.length > 1 ? `#${list.indexOf(token) + 1}` : ''}`
    }
    return `string:${tokenLabel(token)}`
  }
  const tokenKind = (token: Token): string => (typeof token === 'function' ? 'class' : typeof token === 'symbol' ? 'symbol' : 'string')
  return {tokenLabel, tokenId, tokenKind}
}

/**
 * Module identities: the class name. A module class imported with several dynamic
 * configurations (`TypeOrmModule.forFeature`) is told apart by what does not
 * depend on scan order: the modules that import it, then what it provides, and
 * only then its position.
 */
export function moduleKeys(modules: NestModule[], coreProviders: Set<unknown>, tokenLabel: (token: Token) => string) {
  const keys = new Map<NestModule, string>()
  const byModuleName = new Map<string, NestModule[]>()
  for (const module of modules) byModuleName.set(moduleName(module), [...(byModuleName.get(moduleName(module)) ?? []), module])
  const importers = (module: NestModule): string =>
    [
      ...new Set(
        modules
          .filter(
            other => other !== module && other.imports.has(module) && (!module.isGlobal || declaredImportsOf(other).has(module.metatype)),
          )
          .map(other => moduleName(other)),
      ),
    ]
      .toSorted(compareIds)
      .join('+')
  const provided = (module: NestModule): string =>
    [...module.providers.values()]
      .filter(wrapper => wrapper.token !== module.metatype && !coreProviders.has(wrapper.token))
      .map(wrapper => tokenLabel(wrapper.token))
      .toSorted(compareIds)
      .join(',')
  for (const [name, group] of byModuleName) {
    if (group.length === 1) {
      keys.set(group[0]!, name)
      continue
    }
    const named = group.map(module => `${name}@${importers(module)}`)
    const distinct = named.map((key, index) =>
      named.filter(other => other === key).length === 1 ? key : `${key}:${provided(group[index]!)}`,
    )
    const counts = new Map<string, number>()
    distinct.forEach((key, index) => {
      const count = (counts.get(key) ?? 0) + 1
      counts.set(key, count)
      keys.set(group[index]!, distinct.filter(other => other === key).length === 1 ? key : `${key}#${count}`)
    })
  }
  return keys
}
