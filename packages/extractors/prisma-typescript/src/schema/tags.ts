// A ready-made stage for the conventions Prisma teams most often have: documentation tags (`/// @pii` above a field,
// `/// @owner payments` above a model) drawn as data on the tables, views, columns and enums they document. Prisma
// accepts no attributes of a team's own, so its conventions live in documentation comments, which Prisma 5–7's data
// model keeps (a Prisma 8 contract doesn't).
import type {StageName} from '@githubnext/projections-sdk/extractor'
import {MAX_TAG_NAME_LENGTH} from '../constants.ts'
import {PRISMA} from '../pipeline.ts'
import type {DmmfJson} from './dmmf.ts'
import {columnId, enumId, isView, tableId} from './ids.ts'
import {isColumn, type SchemaContext} from './items.ts'
import type {SchemaStage} from './pipeline.ts'

/** The kinds of item a tag is drawn on. */
export type TagKind = 'table' | 'view' | 'column' | 'enum'

/** One data key a tag gives: the kinds it is drawn on, and the tag's name (without its `@`), the key unless given. */
export interface TagField {
  readonly on: TagKind | readonly TagKind[]
  readonly tag?: string
}

/** What `tags` takes for each data key: the kinds it is drawn on, or a `TagField`. */
export type TagSpec = TagKind | readonly TagKind[] | TagField

/** The data the default build draws on each kind, which a tag can't replace. */
export const DRAWN: Readonly<Record<TagKind, readonly string[]>> = {
  table: ['namespace', 'provider'],
  view: ['namespace', 'provider'],
  column: ['table', 'type', 'nativeType', 'databaseType', 'nullable', 'list', 'hasDefault', 'default', 'updatedAt'],
  enum: ['values', 'namespace'],
}

/** A data key or tag name: a letter, then letters, digits, `_`, `-` or `.`. */
const NAME = /^[A-Za-z][\w.-]*$/u

const isName = (name: string): boolean => name.length <= MAX_TAG_NAME_LENGTH && NAME.test(name)

/** An item's documentation tags: each tag's name and its text, without the `@`. A tag written twice keeps its first. */
export function documentationTags(documentation: string | undefined): Map<string, string> {
  const found = new Map<string, string>()
  for (const line of (documentation ?? '').split('\n')) {
    const trimmed = line.trim()
    if (!trimmed.startsWith('@')) continue
    const rest = trimmed.slice(1)
    const end = rest.search(/\s/u)
    const name = end < 0 ? rest : rest.slice(0, end)
    if (!isName(name) || found.has(name)) continue
    found.set(name, end < 0 ? '' : rest.slice(end).trim())
  }
  return found
}

/** The data a stage gives items the default build drew, by item ID: merged into them when the build finishes. */
const annotations = new WeakMap<SchemaContext, Map<string, Map<string, DmmfJson>>>()

/**
 * Gives the item `id`, which the default build draws, the data `key`: `value`. The build adds it to the item when it
 * finishes, and fails if the item already has that key; an item the build didn't draw is left alone.
 */
export function annotate(context: SchemaContext, id: string, key: string, value: DmmfJson): void {
  const byId = annotations.get(context) ?? new Map<string, Map<string, DmmfJson>>()
  annotations.set(context, byId)
  const data = byId.get(id) ?? new Map<string, DmmfJson>()
  byId.set(id, data)
  if (data.has(key)) throw new Error(`${id} is given data.${key} twice`)
  data.set(key, value)
}

/** The data `annotate` gave the context's items, by ID. */
export function annotationsOf(context: SchemaContext): ReadonlyMap<string, ReadonlyMap<string, DmmfJson>> {
  return annotations.get(context) ?? new Map()
}

interface Field {
  readonly key: string
  readonly on: readonly TagKind[]
  readonly tag: string
}

const KINDS: readonly TagKind[] = ['table', 'view', 'column', 'enum']

/** A `TagSpec` as a `TagField`: the kinds alone read the tag named as the key. */
function asField(given: TagSpec): TagField {
  if (typeof given === 'string') return {on: given}
  else if ('on' in given) return given
  else return {on: given}
}

/** Each data key's field, checked as a definition's conventions are: every problem in one error. */
function fields(spec: Readonly<Record<string, TagSpec>>): Field[] {
  const problems: string[] = []
  const result: Field[] = []
  for (const [key, given] of Object.entries(spec)) {
    const field = asField(given)
    const on: readonly TagKind[] = typeof field.on === 'string' ? [field.on] : field.on
    const tag = field.tag ?? key
    if (!isName(key)) problems.push(`${key}: a data key is a letter followed by letters, digits, _, - or .`)
    if (!isName(tag)) problems.push(`${key}: a tag's name is a letter followed by letters, digits, _, - or .`)
    if (!on.length) problems.push(`${key}: name the kinds it is drawn on`)
    for (const kind of on) {
      if (!KINDS.includes(kind)) problems.push(`${key}: ${kind} isn't a kind tags are drawn on (${KINDS.join(', ')})`)
      else if (DRAWN[kind].includes(key)) problems.push(`${key}: the build already draws data.${key} on a ${kind}`)
    }
    result.push({key, on: [...new Set(on)], tag})
  }
  if (problems.length) throw new RangeError(`tags: ${problems.join('; ')}`)
  return result
}

/** The tags stage's name: `tags` makes it, and the default build doesn't include it. */
export const TAGS: StageName = PRISMA.TAGS

/**
 * A stage, `prisma/tags`, that draws documentation tags as data: for each data key, the tag (without its `@`, the key
 * unless given) on items of the kinds it names: `true` for the tag alone, its text when it has one, nothing without
 * the tag. Put it after the tables (`schemaDefaults(options).after(PRISMA.TABLES, tags({pii: 'column', owner:
 * ['table', 'view']}))`). It throws, before it draws anything, on a key or tag that isn't a name, a kind it can't be
 * drawn on, or data the build already draws on that kind.
 */
export function tags(spec: Readonly<Record<string, TagSpec>>): SchemaStage {
  const checked = fields(spec)
  return {
    name: TAGS,
    run(context) {
      const {analysis} = context
      const give = (kind: TagKind, id: string, documentation: string | undefined): void => {
        const found = documentationTags(documentation)
        for (const field of checked.filter(item => item.on.includes(kind))) {
          const text = found.get(field.tag)
          if (text !== undefined) annotate(context, id, field.key, text === '' ? true : text)
        }
      }
      for (const enumeration of analysis.datamodel.enums) give('enum', enumId(analysis, enumeration), enumeration.documentation)
      for (const model of analysis.datamodel.models) {
        give(isView(analysis, model) ? 'view' : 'table', tableId(analysis, model), model.documentation)
        for (const field of model.fields.filter(isColumn)) give('column', columnId(analysis, model, field.name), field.documentation)
      }
    },
  }
}
