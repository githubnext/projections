// The IDs the Prisma 5–7 reader gives what it adds: prisma-schema's, so its extractions compare with the built-in's and
// a Prisma 7 to 8 upgrade keeps item history where the contract reader gives the same IDs.
import {itemId} from '../ids.ts'
import type {DmmfEnum, DmmfModel} from './dmmf.ts'
import type {SchemaAnalysis} from './read.ts'
import {modelBlock} from './spans.ts'

/** A model's database schema: its `@@schema`, from DMMF, else as the schema writes it. */
export function modelNamespace(analysis: SchemaAnalysis, model: DmmfModel): string | null {
  if (model.schema !== undefined) return model.schema
  return modelBlock(analysis.spans, model.name)?.schema ?? null
}

/** Whether a model is a `view` block, which DMMF doesn't say. */
export function isView(analysis: SchemaAnalysis, model: DmmfModel): boolean {
  return analysis.spans.blocks.has(`view:${model.name}`)
}

/** The ID of a model's table or view: its kind, database schema and database name, as prisma-schema's `table_id`. */
export function tableId(analysis: SchemaAnalysis, model: DmmfModel): string {
  return itemId(isView(analysis, model) ? 'view' : 'table', modelNamespace(analysis, model) ?? '', model.dbName ?? model.name)
}

/** The column a model's field is stored in: its `@map`, else its name. */
export function columnName(model: DmmfModel, field: string): string {
  const found = model.fields.find(item => item.name === field)
  return found?.dbName ?? field
}

/** The ID of the column a model's field `field` is stored in. */
export function columnId(analysis: SchemaAnalysis, model: DmmfModel, field: string): string {
  return itemId('column', tableId(analysis, model), columnName(model, field))
}

/** The ID of an enum: its database schema (multiSchema's `@@schema`, which DMMF doesn't keep) and database name. */
export function enumId(analysis: SchemaAnalysis, enumeration: DmmfEnum): string {
  const name = enumeration.dbName ?? enumeration.name
  const namespace = analysis.spans.blocks.get(`enum:${enumeration.name}`)?.schema
  return namespace === undefined ? itemId('enum', name) : itemId('enum', namespace, name)
}

/** A `@db.*` native type as the database names it, as prisma-schema's `database_type`: `@db.VarChar(200)` is `varchar(200)`. */
export function databaseType(name: string, args: readonly string[]): string {
  let base = name.toLowerCase()
  if (name === 'DoublePrecision') base = 'double precision'
  else if (name.startsWith('Unsigned') && name.length > 'Unsigned'.length) base = `${name.slice('Unsigned'.length).toLowerCase()} unsigned`
  if (!args.length) return base
  const list = args.map(argument => argument.toLowerCase()).join(',')
  const space = base.indexOf(' ')
  if (space >= 0 && name.startsWith('Unsigned')) return `${base.slice(0, space)}(${list})${base.slice(space)}`
  return `${base}(${list})`
}
