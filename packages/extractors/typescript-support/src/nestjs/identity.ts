import {compareIds} from '../values.js'
import {classIdentities, type ClassOrigins} from './classes.js'
import {declaredImportsOf} from './metadata.js'
import type {NestModule, Token} from './model.js'

export type TokenIdentities = ReturnType<typeof tokenIdentities>

/**
 * Stable token identities: class tokens as {@link classIdentities} names them among the `kept` tokens, string tokens
 * by value and symbol tokens by description.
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
  const classId = classIdentities(kept, origins)
  const tokenLabel = (token: Token): string =>
    typeof token === 'function' ? token.name || '<anonymous class>' : typeof token === 'symbol' ? token.toString() : String(token)
  const tokenId = (token: Token): string => {
    if (typeof token === 'function') return `class:${classId(token)}`
    if (typeof token === 'symbol') {
      const list = symbols.get(token.description ?? '') ?? [token]
      return `symbol:${token.description ?? ''}${list.length > 1 ? `#${list.indexOf(token) + 1}` : ''}`
    }
    return `string:${String(token)}`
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
  for (const module of modules) byModuleName.set(module.name, [...(byModuleName.get(module.name) ?? []), module])
  const importers = (module: NestModule): string =>
    [
      ...new Set(
        modules
          .filter(
            other => other !== module && other.imports.has(module) && (!module.isGlobal || declaredImportsOf(other).has(module.metatype)),
          )
          .map(other => other.name),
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
