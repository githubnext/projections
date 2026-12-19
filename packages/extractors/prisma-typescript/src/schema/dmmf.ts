// The part of Prisma's DMMF (its "data model meta format") this reader uses: the data model the project's Prisma
// resolves from a schema. Prisma calls DMMF internal and changes it between minor versions, so every field read here
// is optional, and what Prisma 5 lacks (`nativeType`, `relationOnUpdate`, a model's `schema`) comes from the scanner.

/** A value as DMMF writes it. */
export type DmmfJson = null | boolean | number | string | DmmfJson[] | {[key: string]: DmmfJson}

/** A field of a model: a column (`scalar`, `enum`), a relation or a composite type (`object`). */
export interface DmmfField {
  readonly name: string
  readonly dbName?: string | null
  readonly kind: 'scalar' | 'enum' | 'object' | 'unsupported'
  readonly type: string
  readonly isList: boolean
  readonly isRequired: boolean
  readonly hasDefaultValue: boolean
  readonly default?: DmmfJson
  readonly isUpdatedAt?: boolean
  /** `@db.VarChar(200)` as `['VarChar', ['200']]`; Prisma 6 and 7 only. */
  readonly nativeType?: readonly [string, readonly string[]] | null
  readonly relationName?: string
  readonly relationFromFields?: readonly string[]
  readonly relationToFields?: readonly string[]
  readonly relationOnDelete?: string
  /** Prisma 6 and 7 only. */
  readonly relationOnUpdate?: string
  readonly documentation?: string
}

/** A `model` or `view` block: views are models to DMMF. */
export interface DmmfModel {
  readonly name: string
  readonly dbName: string | null
  /** Its `@@schema`; Prisma 6 and 7 only. */
  readonly schema?: string | null
  readonly fields: readonly DmmfField[]
  readonly documentation?: string
}

/** An enum and its values, each with its `@map`. */
export interface DmmfEnum {
  readonly name: string
  readonly dbName?: string | null
  readonly values: readonly {readonly name: string; readonly dbName?: string | null; readonly documentation?: string}[]
  readonly documentation?: string
}

/** A field of a key or index, with its sort order, prefix length and operator class. */
export interface DmmfIndexField {
  readonly name: string
  readonly sortOrder?: string
  readonly length?: number
  readonly operatorClass?: string
}

/** A primary key (`id`), unique constraint (`unique`) or index (`normal`, `fulltext`) of a model. */
export interface DmmfIndex {
  readonly model: string
  readonly type: 'id' | 'unique' | 'normal' | 'fulltext'
  readonly isDefinedOnField: boolean
  readonly dbName?: string | null
  readonly algorithm?: string
  readonly clustered?: boolean
  readonly fields: readonly DmmfIndexField[]
}

/** The data model a schema declares, as the project's Prisma resolves it. */
export interface Datamodel {
  readonly models: readonly DmmfModel[]
  readonly enums: readonly DmmfEnum[]
  readonly types: readonly DmmfModel[]
  readonly indexes: readonly DmmfIndex[]
}

function object(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

function isDatamodel(value: unknown): value is Datamodel {
  return (
    object(value) && Array.isArray(value.models) && Array.isArray(value.enums) && Array.isArray(value.types) && Array.isArray(value.indexes)
  )
}

/** The data model in `get_dmmf`'s JSON, checked: Prisma 5.0 and newer write `datamodel.indexes`. */
export function parseDatamodel(text: string, label: string): Datamodel {
  const document: unknown = JSON.parse(text)
  const datamodel = object(document) ? document.datamodel : undefined
  if (!isDatamodel(datamodel)) throw new Error(`The Prisma schema engine in ${label} returned no data model with indexes`)
  return datamodel
}
