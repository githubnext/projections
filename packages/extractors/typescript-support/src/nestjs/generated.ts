import type {ClassOrigins} from './classes.js'
import type {NestModule} from './model.js'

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
export function isMixin(token: unknown): token is (...args: never[]) => unknown {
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

/** A class's name with the package it comes from, if any (`Name@<package>`), as `classIdentities` writes it. */
export function packaged(name: string, token: unknown, origins: ClassOrigins): string {
  const owner = origins.packages.get(token)
  return owner ? `${name}@${owner}` : name
}

/** The string token with its random parts (see {@link RANDOM_PART}) replaced, or undefined when it has none. */
export function withoutRandomParts(token: unknown, replacement: string): string | undefined {
  if (typeof token !== 'string') return undefined
  const replaced = token.replaceAll(RANDOM_PART, replacement)
  return replaced === token ? undefined : replaced
}

/**
 * Labels and IDs for the tokens Nest makes up on every boot, from what doesn't change: a {@link isMixin mixin} by the
 * name it was declared with (and its package, as `classIdentities` names a package's class), a string token with
 * its random part replaced by the name of the first module that registers it
 * (`CONFIGURABLE_MODULE_OPTIONS[QueueModule]`). Several alike in one module are numbered `#1`, `#2` in the order that
 * module registers them, so another configuration of a dynamic module never renumbers this one's.
 */
export function generatedTokens(modules: NestModule[], origins: ClassOrigins) {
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
