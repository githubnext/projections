// The Prisma 5–7 reader's enums, tables, views and columns.
import type {DmmfEnum, DmmfField, DmmfJson} from './dmmf.ts'
import {columnId, databaseType, enumId, isView, modelNamespace, tableId} from './ids.ts'
import {add, connect, isColumn, type SchemaContext} from './items.ts'
import {modelBlock} from './spans.ts'

/** Adds each enum, with its values by their database names. */
export function addEnums(context: SchemaContext): void {
  const {analysis} = context
  for (const enumeration of analysis.datamodel.enums) {
    const block = analysis.spans.blocks.get(`enum:${enumeration.name}`)
    const values = enumeration.values.map(value => value.dbName ?? value.name)
    const data: Record<string, DmmfJson> = block?.schema === undefined ? {values} : {values, namespace: block.schema}
    add(context, {id: enumId(analysis, enumeration), kind: 'enum', label: enumeration.dbName ?? enumeration.name, data}, block)
  }
}

/** A function default as Prisma 6 and 7 write it: Prisma 5 names some with their parentheses (`nanoid()`). */
function functionName(value: DmmfJson): DmmfJson {
  if (typeof value !== 'object' || value === null || Array.isArray(value) || typeof value.name !== 'string') return value
  return {...value, name: value.name.replace(/\(\)$/u, '')}
}

/** A column's default, with an enum's values by their database names. */
function columnDefault(field: DmmfField, enumeration: DmmfEnum | undefined): DmmfJson {
  const value = functionName(field.default ?? null)
  if (enumeration === undefined) return value
  const mapped = (item: DmmfJson): DmmfJson => {
    const found = typeof item === 'string' ? enumeration.values.find(entry => entry.name === item) : undefined
    return found ? (found.dbName ?? found.name) : item
  }
  return Array.isArray(value) ? value.map(mapped) : mapped(value)
}

/** Adds each table and view, and its columns with their enums. */
export function addTables(context: SchemaContext): void {
  const {analysis} = context
  for (const model of analysis.datamodel.models) {
    const block = modelBlock(analysis.spans, model.name)
    const table = add(
      context,
      {
        id: tableId(analysis, model),
        kind: isView(analysis, model) ? 'view' : 'table',
        label: model.dbName ?? model.name,
        data: {namespace: modelNamespace(analysis, model), provider: analysis.provider},
      },
      block,
    )
    for (const field of model.fields.filter(isColumn)) {
      const at = block?.fields.get(field.name)
      const enumeration = field.kind === 'enum' ? analysis.datamodel.enums.find(item => item.name === field.type) : undefined
      const native = field.nativeType === undefined ? at?.nativeType : (field.nativeType ?? undefined)
      const column = add(
        context,
        {
          id: columnId(analysis, model, field.name),
          kind: 'column',
          label: field.dbName ?? field.name,
          data: {
            table,
            type: enumeration ? enumId(analysis, enumeration) : field.type,
            nativeType: native ? [native[0], [...native[1]]] : null,
            databaseType: native ? databaseType(native[0], native[1]) : null,
            nullable: !field.isRequired,
            list: field.isList,
            hasDefault: field.hasDefaultValue,
            default: columnDefault(field, enumeration),
            updatedAt: field.isUpdatedAt ?? false,
          },
        },
        at,
      )
      connect(context, 'contains', [table, column], at)
      if (enumeration) connect(context, 'enum-type', [column, enumId(analysis, enumeration)], at)
    }
  }
}
