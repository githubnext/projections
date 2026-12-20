// The Prisma 5–7 reader's foreign keys and implicit many-to-many relations.
import {columnsKey, itemId} from '../ids.ts'
import type {DmmfField, DmmfModel} from './dmmf.ts'
import {columnId, columnName, tableId} from './ids.ts'
import {add, connect, isColumn, type SchemaContext} from './items.ts'
import {modelBlock} from './spans.ts'

function addForeignKey(context: SchemaContext, model: DmmfModel, target: DmmfModel, field: DmmfField): void {
  const {analysis} = context
  const at = modelBlock(analysis.spans, model.name)?.fields.get(field.name)
  const from = field.relationFromFields ?? []
  const to = field.relationToFields ?? []
  const columns = from.map(name => columnName(model, name))
  const table = tableId(analysis, model)
  const referenced = tableId(analysis, target)
  const onUpdate = field.relationOnUpdate ?? ('relationOnUpdate' in field ? undefined : at?.onUpdate)
  const constraint = add(
    context,
    {
      id: itemId('constraint', table, 'foreign-key', columnsKey(columns), referenced),
      kind: 'constraint',
      label: `foreign-key (${columns.join(', ')})`,
      data: {
        table,
        type: 'foreign-key',
        columns,
        target: referenced,
        references: to.map(name => columnName(target, name)),
        onDelete: field.relationOnDelete ?? null,
        onUpdate: onUpdate ?? null,
      },
    },
    at,
  )
  connect(context, 'contains', [table, constraint], at)
  connect(context, 'references', [constraint, referenced], at)
  for (const [position, name] of from.entries()) {
    if (!model.fields.some(item => item.name === name && isColumn(item))) continue
    const column = columnId(analysis, model, name)
    connect(context, 'constrains', [constraint, column], at)
    const reference = to[position]
    if (reference !== undefined && target.fields.some(item => item.name === reference && isColumn(item))) {
      connect(context, 'foreign-key', [column, columnId(analysis, target, reference)], at, constraint)
    }
  }
}

/** Compares IDs by UTF-16 code units, as prisma-schema orders a many-to-many relation's ends. */
function byUnits(left: string, right: string): number {
  if (left === right) return 0
  return left < right ? -1 : 1
}

function isImplicitManyToMany(model: DmmfModel, field: DmmfField, target: DmmfModel): boolean {
  if (!field.isList || (field.relationFromFields ?? []).length) return false
  return target.fields.some(
    other =>
      other !== field &&
      other.kind === 'object' &&
      other.type === model.name &&
      other.relationName === field.relationName &&
      other.isList &&
      !(other.relationFromFields ?? []).length,
  )
}

/** Adds each foreign key, with the columns it constrains and references. */
export function addForeignKeys(context: SchemaContext): void {
  const {models} = context.analysis.datamodel
  for (const model of models) {
    for (const field of model.fields) {
      const target = field.kind === 'object' ? models.find(item => item.name === field.type) : undefined
      if (target && (field.relationFromFields ?? []).length) addForeignKey(context, model, target, field)
    }
  }
}

/** Adds each implicit many-to-many relation, once for both of its sides. */
export function addManyToMany(context: SchemaContext): void {
  const {analysis} = context
  const {models} = analysis.datamodel
  for (const model of models) {
    for (const field of model.fields) {
      const target = field.kind === 'object' ? models.find(item => item.name === field.type) : undefined
      if (!target || !isImplicitManyToMany(model, field, target)) continue
      const [first = '', second = ''] = [tableId(analysis, model), tableId(analysis, target)].toSorted(byUnits)
      const at = modelBlock(analysis.spans, model.name)?.fields.get(field.name)
      const relation = field.relationName ?? ''
      // The other side adds the same relationship, which the graph keeps once.
      connect(context, 'many-to-many', [first, second], at, relation, {implicit: true})
    }
  }
}
