// Declarations that would share a name, told apart by the part of them that differs: how .NET documentation and IDEs
// name overloads (`AddRedis(IDistributedApplicationBuilder, String, Int32?)`), and an import names the same export of
// two packages (`@sveltejs/adapter-bun · AdapterOptions.envPrefix`). Only names that collide get the extra part, and
// a declaration's readable ID is the last resort.
import type {Entity, Extraction} from '@githubnext/projections-schemas'
import type {ComparisonModel} from '@githubnext/projections-renderer-kit'
import {mostIdDecodings} from './constants.js'

/** What goes between a declaration's package and its name, when its package tells it apart. */
export const PACKAGE_SEPARATOR = ' · '

/**
 * What can tell declarations of the same name apart, in the order each is tried: their packages, their parameters'
 * types without namespaces (`Int32?`), the same types in full (`System.Int32?`), and their readable IDs. Each is added
 * only where it tells apart some of the declarations still sharing a name.
 */
export type Part = 'package' | 'parameters' | 'types' | 'id'
const PARTS: readonly Part[] = ['package', 'parameters', 'types', 'id']

/** What a declaration offers to tell it apart: its package and each of its signatures' parameter types. */
export interface Facts {
  package?: string | undefined
  signatures: string[][]
}

/** What a declaration without facts offers to tell it apart: nothing. */
export const NO_FACTS: Facts = {signatures: []}

/** How a declaration is named once its parts are chosen. */
export interface Spelling {
  /** Its name spelled from its containers' labels (`Response.headers`). */
  base: string
  facts: Facts
  /** Its readable ID, the last resort. */
  readable: string
}

/** A declaration's name with `parts`: package first, then its parameters, or its readable ID alone. */
export function spell({base, facts, readable}: Spelling, parts: readonly Part[]): string {
  if (parts.includes('id')) return readable
  const owner = parts.includes('package') && facts.package ? `${facts.package}${PACKAGE_SEPARATOR}` : ''
  return `${owner}${base}${parameterList(facts, parts)}`
}

/** A declaration's parameter types, as a call lists them (`(IResourceBuilder<T>, Int32?)`), one list per signature. */
function parameterList(facts: Facts, parts: readonly Part[]): string {
  const full = parts.includes('types')
  if (!full && !parts.includes('parameters')) return ''
  return facts.signatures.map(types => `(${types.map(text => (full ? text : withoutNamespaces(text))).join(', ')})`).join(' | ')
}

/**
 * The parts each of a group of declarations that share a name needs: tried in order, a part is added only to the
 * declarations it tells apart from others still sharing their name, and a part that tells none of them apart is
 * skipped. `spelling` gives a declaration's name with any parts.
 */
export function partsApart(ids: readonly string[], spelling: (id: string, parts: readonly Part[]) => string): Map<string, Part[]> {
  const chosen = new Map<string, Part[]>()
  const settle = (group: readonly string[], parts: readonly Part[], from: number): void => {
    if (group.length < 2) {
      for (const id of group) chosen.set(id, [...parts])
      return
    }
    for (const [index, part] of PARTS.entries()) {
      if (index < from) continue
      const tried = [...parts, part]
      const names = new Map<string, string[]>()
      for (const id of group) {
        const name = spelling(id, tried)
        names.set(name, [...(names.get(name) ?? []), id])
      }
      if (names.size === 1) continue
      for (const shared of names.values()) settle(shared, tried, index + 1)
      return
    }
    // Nothing tells them apart (the same ID in both revisions): each keeps what it has.
    for (const id of group) chosen.set(id, [...parts])
  }
  settle(ids, [], 0)
  return chosen
}

/** Each declaration's facts in one extraction: its parameters' types, and its package, its own or its nearest container's. */
export function factsOf(extraction: Extraction, parent: ReadonlyMap<string, string>): Map<string, Facts> {
  const byId = new Map(extraction.entities.map(entity => [entity.id, entity]))
  const facts = new Map<string, Facts>()
  for (const entity of extraction.entities) {
    let owner: string | undefined
    const seen = new Set<string>()
    for (let at: Entity | undefined = entity; at && owner === undefined && !seen.has(at.id); at = byId.get(parent.get(at.id) ?? '')) {
      seen.add(at.id)
      owner = packageOf(at)
    }
    facts.set(entity.id, {package: owner, signatures: signaturesOf(entity)})
  }
  return facts
}

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value)

/** A declaration's own package, as an extractor that reads several records it (`data.package`). */
function packageOf(entity: Entity): string | undefined {
  const value = entity.data?.package
  return typeof value === 'string' && value !== '' ? value : undefined
}

/** Each of a declaration's signatures' parameter types, from its contract (`data.contract.signatures`). */
function signaturesOf(entity: Entity): string[][] {
  const contract = entity.data?.contract
  const signatures = isRecord(contract) && Array.isArray(contract.signatures) ? contract.signatures : []
  return signatures.flatMap(signature => {
    if (!isRecord(signature) || !Array.isArray(signature.parameters)) return []
    return [
      signature.parameters.map(parameter => {
        const type = isRecord(parameter) && isRecord(parameter.type) ? parameter.type.text : undefined
        return typeof type === 'string' ? type : '?'
      }),
    ]
  })
}

/**
 * A string literal in a type, which is never shortened, or a qualifier: identifiers and the `.` after each, followed by
 * another identifier (`System.` in `System.Int32`).
 */
const QUALIFIED = /("(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*')|(?:[\p{L}_$][\p{L}\p{N}_$]*\.)+(?=[\p{L}_$])/gu

/**
 * A type's text without the namespaces it qualifies names with, as documentation lists overloads:
 * `Aspire.Hosting.ApplicationModel.IResourceBuilder<Aspire.Hosting.Redis.RedisCommanderResource>` is
 * `IResourceBuilder<RedisCommanderResource>`. String literals are kept as they are.
 */
export function withoutNamespaces(text: string): string {
  return text.replaceAll(QUALIFIED, (_match, quoted: string | undefined) => quoted ?? '')
}

/** An ID as people read it: extractors percent-encode the IDs nested in it (`ts-api%3A(root)` is `ts-api:(root)`). */
export function readableId(id: string): string {
  let text = id
  for (let depth = 0; depth < mostIdDecodings && /%[0-9A-F]{2}/iu.test(text); depth++) {
    try {
      text = decodeURIComponent(text)
    } catch {
      break
    }
  }
  return text
}

/**
 * Each declaration's name as code would spell it: the labels of the declarations that contain it and its own, joined
 * with `.` (`Response.headers`), from one extraction's `contains` relationships. A label that already starts with its
 * container's label and a separator (`specify bundle add` in `specify bundle`) spells the path itself, so it replaces
 * that label instead of repeating it. Where two declarations would share a name, each gets the part that tells them
 * apart (see `partsApart`): its package (`@sveltejs/adapter-bun · AdapterOptions.envPrefix`), its parameters' types
 * (`WithHostPort(IResourceBuilder<RedisCommanderResource>, Int32?)`), or, as a last resort, its readable ID.
 */
export function qualifiedNames(extraction: Extraction): Map<string, string> {
  return comparisonNames({before: extraction, after: extraction}).after
}

/**
 * Both revisions' qualified names (see `qualifiedNames`). A declaration whose name is shared in either revision is told
 * apart by the same parts in both, chosen from its After facts (Before's when removed), so a name that becomes unique
 * (one of two same-named declarations removed) doesn't read as a rename.
 */
export function comparisonNames(model: Pick<ComparisonModel, 'before' | 'after'>): {
  before: Map<string, string>
  after: Map<string, string>
} {
  const before = spelledNames(model.before),
    after = spelledNames(model.after)
  const facts = {before: factsOf(model.before, before.parent), after: factsOf(model.after, after.parent)}
  const shared = new Set([...sharedNames(before.names), ...sharedNames(after.names)])
  // Declarations sharing a name, grouped by the name they have in After, or in Before when removed.
  const nameOf = (id: string): string => after.names.get(id) ?? before.names.get(id) ?? id
  const groups = new Map<string, string[]>()
  for (const id of new Set([...after.names.keys(), ...before.names.keys()])) {
    if (!shared.has(after.names.get(id) ?? '') && !shared.has(before.names.get(id) ?? '')) continue
    groups.set(nameOf(id), [...(groups.get(nameOf(id)) ?? []), id])
  }
  const spelling = (id: string) => ({
    base: nameOf(id),
    facts: facts.after.get(id) ?? facts.before.get(id) ?? NO_FACTS,
    readable: readableId(id),
  })
  const parts = new Map<string, Part[]>()
  for (const ids of groups.values()) {
    for (const [id, chosen] of partsApart(ids, (item, tried) => spell(spelling(item), tried))) parts.set(id, chosen)
  }
  const named = (names: ReadonlyMap<string, string>, sideFacts: ReadonlyMap<string, Facts>) =>
    new Map(
      [...names].map(([id, base]) => [
        id,
        spell({base, facts: sideFacts.get(id) ?? NO_FACTS, readable: readableId(id)}, parts.get(id) ?? []),
      ]),
    )
  return {before: named(before.names, facts.before), after: named(after.names, facts.after)}
}

/** The names more than one declaration has. */
function sharedNames(names: ReadonlyMap<string, string>): Set<string> {
  const counts = new Map<string, number>()
  for (const name of names.values()) counts.set(name, (counts.get(name) ?? 0) + 1)
  return new Set([...counts].filter(([, count]) => count > 1).map(([name]) => name))
}

/**
 * Each declaration's name spelled from its containers' labels and its own, before shared names are told apart, and
 * each declaration's container.
 */
function spelledNames(extraction: Extraction): {names: Map<string, string>; parent: Map<string, string>} {
  const labels = new Map(extraction.entities.map(entity => [entity.id, entity.label]))
  const parent = new Map<string, string>()
  for (const relationship of extraction.relationships) {
    if (relationship.kind === 'contains' && labels.has(relationship.from)) parent.set(relationship.to, relationship.from)
  }
  const names = new Map<string, string>()
  for (const {id, label} of extraction.entities) {
    const chain = [label]
    const seen = new Set([id])
    for (let up = parent.get(id); up !== undefined && !seen.has(up); up = parent.get(up)) {
      seen.add(up)
      chain.unshift(labels.get(up) ?? up)
    }
    let [name, outer] = ['', '']
    for (const inner of chain) {
      if (name === '') name = inner
      else name = spellsPath(inner, outer) ? name.slice(0, name.length - outer.length) + inner : `${name}.${inner}`
      outer = inner
    }
    names.set(id, name)
  }
  return {names, parent}
}

/**
 * Whether `label` starts with its container's label and a separator, as a full path does (`specify bundle add`): a
 * character that can't continue an identifier (not a letter, digit, combining mark, `_`, `$` or joiner).
 */
function spellsPath(label: string, container: string): boolean {
  return (
    label.length > container.length &&
    label.startsWith(container) &&
    /^[^\p{ID_Continue}$\u200C\u200D]/u.test(label.slice(container.length))
  )
}
