import type {Entity, Extraction} from '@githubnext/projections-schemas'
import {compareIds, sameValue, type ComparisonModel, type Folded} from '@githubnext/projections-renderer-kit'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import type {RendererKind} from '@githubnext/projections-renderer-sdk/protocol'
import type {Side} from './signature.js'
import {NO_FACTS, factsOf, partsApart, spell, type Facts, type Part} from './names.js'
export {declarationLimit, compactRows} from './constants.js'

/** Declarations one revision exports, in its own ID order, so each side lists exactly what its extraction alone would. */
export function revisionRows(model: ComparisonModel, side: Side): EntityChange<Entity>[] {
  return model.entities.filter(row => row[side]).toSorted((a, b) => compareIds(a[side]!.id, b[side]!.id))
}

/** Every declaration of a comparison, removed ones included, in ID order. */
export function comparisonRows(model: ComparisonModel): EntityChange<Entity>[] {
  return model.entities.toSorted((a, b) => compareIds(a.id, b.id))
}

/** An ID as people read it: extractors percent-encode the IDs nested in it (`ts-api%3A(root)` is `ts-api:(root)`). */
export function readableId(id: string): string {
  let text = id
  for (let depth = 0; depth < 8 && /%[0-9A-F]{2}/iu.test(text); depth++) {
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
      chain.unshift(labels.get(up)!)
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
 * What declarations are called in a fold or notice: the definition's noun for their kind
 * (`presentation.kinds.<kind>.noun`) when they all have the same one, as the summary bar counts them; otherwise
 * "declaration". Singular for one.
 */
export function declarationNoun(entities: readonly Entity[], kinds: Record<string, RendererKind> | undefined, count: number): string {
  const nounOf = (entity: Entity) => (kinds && Object.hasOwn(kinds, entity.kind) ? kinds[entity.kind]?.noun : undefined)
  // Kinds can name the same noun separately, so nouns compare by their words.
  const words = new Set(entities.map(entity => JSON.stringify(nounOf(entity) ?? null)))
  const noun = entities[0] && nounOf(entities[0])
  const named = words.size === 1 && noun ? noun : {singular: 'declaration', plural: 'declarations'}
  return count === 1 ? named.singular : named.plural
}

/** One `data` value that differs between two versions of a declaration, nested objects named by dotted path. */
export interface DataChange {
  path: string
  before: unknown
  after: unknown
}

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value)

/**
 * One of a declaration's attributes (`data.attributes`): what its contract says beside its signature, a name and a
 * value (`security` `petstore_auth(read:pets)`). A quiet one (a type's `format` or `pattern`) is drawn with less
 * emphasis, so a change to it doesn't dominate its row.
 */
export interface Attribute {
  name: string
  value: string
  quiet: boolean
}

/** A declaration's attributes, in order: the well-formed items of `data.attributes`, each name once. */
export function attributesOf(entity: Entity | undefined): Attribute[] {
  const items = entity?.data?.attributes
  if (!Array.isArray(items)) return []
  const seen = new Set<string>()
  return items.flatMap(item => {
    if (!isRecord(item) || typeof item.name !== 'string' || typeof item.value !== 'string' || seen.has(item.name)) return []
    seen.add(item.name)
    return [{name: item.name, value: item.value, quiet: item.quiet === true}]
  })
}

/** An attribute in a comparison: in both revisions (its value the same or changed), or only in one. */
export interface AttributeChange {
  name: string
  quiet: boolean
  status: 'unchanged' | 'modified' | 'added' | 'removed'
  before?: string
  after?: string
}

/** Two revisions' attributes by name: After's in its order, then those only Before has, in its. */
export function attributeChanges(before: Entity | undefined, after: Entity | undefined): AttributeChange[] {
  const was = new Map(attributesOf(before).map(attribute => [attribute.name, attribute]))
  const now = attributesOf(after)
  const changes: AttributeChange[] = now.map(({name, value, quiet}) => {
    const previous = was.get(name)
    if (!previous) return {name, quiet, status: before ? 'added' : 'unchanged', after: value}
    return {name, quiet, status: previous.value === value ? 'unchanged' : 'modified', before: previous.value, after: value}
  })
  const names = new Set(now.map(attribute => attribute.name))
  for (const {name, value, quiet} of was.values()) {
    if (!names.has(name)) changes.push({name, quiet, status: after ? 'removed' : 'unchanged', before: value})
  }
  return changes
}

/**
 * What changed in a modified declaration's `data` besides its signature and attributes, which the row draws itself: every other field
 * (a `description`), and the `contract` facts too when the signature is the same, since then nothing else shows the
 * change (an attribute added, `contract.attributes`). Nested objects are compared field by field, in path order.
 */
export function dataChanges(before: Entity, after: Entity): DataChange[] {
  const signatureChanged = !sameValue(before.data?.signature, after.data?.signature)
  const changes: DataChange[] = []
  const walk = (path: string, a: unknown, b: unknown) => {
    if (sameValue(a, b)) return
    if (isRecord(a) && isRecord(b)) {
      for (const key of [...new Set([...Object.keys(a), ...Object.keys(b)])].toSorted()) walk(`${path}.${key}`, a[key], b[key])
    } else changes.push({path, before: a, after: b})
  }
  const a = before.data ?? {},
    b = after.data ?? {}
  for (const key of [...new Set([...Object.keys(a), ...Object.keys(b)])].toSorted()) {
    // The row draws its signature and its attributes itself.
    if (key === 'signature' || key === 'attributes' || (key === 'contract' && signatureChanged)) continue
    walk(key, a[key], b[key])
  }
  return changes
}

/**
 * A folded list drawn with at most `limit` declarations: entries in order until the limit, counting a fold's opened run
 * and any declaration outside a fold; then only the declarations `keep` keeps (the changes and what contains them),
 * however many. Also how many it draws and would draw.
 */
export function limitEntries<T>(
  entries: readonly Folded<T>[],
  limit: number,
  keep: (item: T) => boolean = () => false,
): {entries: Folded<T>[]; drawn: number; total: number} {
  const kept: Folded<T>[] = []
  let drawn = 0,
    total = 0
  for (const entry of entries) {
    if (entry.type !== 'item') {
      if (drawn < limit) kept.push(entry)
      continue
    }
    total++
    if (drawn >= limit && !keep(entry.item)) continue
    kept.push(entry)
    drawn++
  }
  return {entries: kept, drawn, total}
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
