// The Prisma 5–7 reader's primary keys, unique constraints and indexes.
import {columnsKey, itemId} from '../ids.ts'
import type {DmmfIndex, DmmfJson} from './dmmf.ts'
import {columnId, columnName, tableId} from './ids.ts'
import {add, connect, isColumn, type SchemaContext} from './items.ts'
import type {SchemaAnalysis} from './read.ts'
import {modelBlock, type Location} from './spans.ts'

/** What a key or index is in the extraction, by DMMF's index type. */
const KEY_KINDS: Readonly<Record<DmmfIndex['type'], string>> = {id: 'primary-key', unique: 'unique', normal: 'index', fulltext: 'index'}

/** The block attribute that declares each DMMF index type when it isn't written on a field. */
const KEY_ATTRIBUTES: Readonly<Record<DmmfIndex['type'], string>> = {id: 'id', unique: 'unique', normal: 'index', fulltext: 'fulltext'}

/** Where a key or index is declared: on its field, or the matching block attribute, in order. */
function keyLocation(analysis: SchemaAnalysis, index: DmmfIndex, nth: number): Location | undefined {
  const block = modelBlock(analysis.spans, index.model)
  if (index.isDefinedOnField) return block?.fields.get(index.fields[0]?.name ?? '')
  return block?.attributes.filter(attribute => attribute.name === KEY_ATTRIBUTES[index.type])[nth]
}

/** Adds each primary key, unique constraint and index, with its fields' sort order, length and operator class. */
export function addKeys(context: SchemaContext): void {
  const {analysis} = context
  const seen = new Map<string, number>()
  for (const index of analysis.datamodel.indexes) {
    const model = analysis.datamodel.models.find(item => item.name === index.model)
    if (!model) continue
    const counter = `${index.model}/${index.type}`
    const nth = index.isDefinedOnField ? 0 : (seen.get(counter) ?? 0)
    if (!index.isDefinedOnField) seen.set(counter, nth + 1)
    const at = keyLocation(analysis, index, nth)
    const kind = KEY_KINDS[index.type]
    const table = tableId(analysis, model)
    const columns = index.fields.map(field => columnName(model, field.name))
    const name = index.dbName ?? null
    const fields = index.fields.map(field => ({
      name: columnName(model, field.name),
      ...(field.sortOrder === undefined ? {} : {sortOrder: field.sortOrder}),
      ...(field.length === undefined ? {} : {length: field.length}),
      ...(field.operatorClass === undefined ? {} : {operatorClass: field.operatorClass}),
    }))
    const data: Record<string, DmmfJson> = {table}
    if (index.algorithm !== undefined) data.algorithm = index.algorithm
    if (index.clustered !== undefined) data.clustered = index.clustered
    data.type = kind
    if (index.type === 'normal' || index.type === 'fulltext') data.indexType = index.type
    data.fields = fields
    data.databaseName = name
    const constraint = add(
      context,
      {
        id: itemId('constraint', table, kind, name ?? columnsKey(columns)),
        kind: 'constraint',
        label: name ?? `${kind} (${columns.join(', ')})`,
        data,
      },
      at,
    )
    connect(context, 'contains', [table, constraint], at)
    for (const field of index.fields) {
      if (model.fields.some(item => item.name === field.name && isColumn(item))) {
        connect(context, 'constrains', [constraint, columnId(analysis, model, field.name)], at)
      }
    }
  }
}
