// The default build's tables, columns and enums.
import type {Column, ColumnDefault, Contract, ContractJson, Generator} from './contract.ts'
import {columnId, enumId, namespaceOf, tableId} from './ids.ts'
import {add, connect, tables, type ContractContext} from './items.ts'

/** Prisma's names for the databases a contract targets, as prisma-schema's tables give their `provider`. */
const PROVIDERS: Readonly<Record<string, string>> = {postgres: 'postgresql'}

/** The database enum type each value set is stored as, keyed `namespace/valueSet`, from the columns that use it. */
function storedAs(contract: Contract): Map<string, string> {
  const types = new Map<string, string>()
  for (const [, , table] of tables(contract)) {
    for (const column of Object.values(table.columns)) {
      const typeName = column.typeParams?.typeName
      if (column.valueSet && typeof typeName === 'string') {
        types.set(`${column.valueSet.namespaceId}/${column.valueSet.entityName}`, typeName)
      }
    }
  }
  return types
}

/** The enum a column's values come from: its database enum type when it has one, else its value set. */
export function columnEnum(contract: Contract, column: Column): string | undefined {
  if (!column.valueSet) return undefined
  const typeName = column.typeParams?.typeName
  const name = typeof typeName === 'string' ? typeName : column.valueSet.entityName
  return enumId(contract, column.valueSet.namespaceId, name)
}

/** An enum's value as the database renderer names it: a string as it is, any other literal as `{name, value}`. */
function member(value: ContractJson): ContractJson {
  return typeof value === 'string' ? value : {name: JSON.stringify(value), value}
}

/** Adds each enum: each database enum type, and each value set stored as anything else (a text column's values). */
export function addEnums(context: ContractContext): void {
  const {contract} = context.analysis
  const stored = storedAs(contract)
  for (const [namespaceId, namespace] of Object.entries(contract.storage.namespaces)) {
    const namespaced = namespaceOf(contract, namespaceId)
    const data = (values: readonly ContractJson[]): Record<string, ContractJson> =>
      namespaced === null ? {values: values.map(member)} : {values: values.map(member), namespace: namespaced}
    for (const nativeEnum of Object.values(namespace.entries.native_enum ?? {})) {
      add(context, {
        id: enumId(contract, namespaceId, nativeEnum.typeName),
        kind: 'enum',
        label: nativeEnum.typeName,
        data: data(nativeEnum.members),
      })
    }
    for (const [name, valueSet] of Object.entries(namespace.entries.valueSet ?? {})) {
      if (stored.has(`${namespaceId}/${name}`)) continue
      add(context, {id: enumId(contract, namespaceId, name), kind: 'enum', label: name, data: data(valueSet.values)})
    }
  }
}

/** A column's type without its target's prefix or parameters: `pg/varchar` is `varchar`. */
export function storageType(column: Column): string {
  const dataType = column.dataType ?? column.codecId.replace(/@\d+$/u, '')
  const slash = dataType.indexOf('/')
  return slash < 0 ? dataType : dataType.slice(slash + 1)
}

/** The parameters a database type is written with, in the order the database writes them. */
const TYPE_PARAMETERS = ['length', 'precision', 'scale'] as const

/** A column's database type with its parameters, `varchar(160)` or `numeric(10,2)`; `null` when it has none. */
export function databaseType(column: Column): string | null {
  const parameters = TYPE_PARAMETERS.map(name => column.typeParams?.[name]).filter(value => typeof value === 'number')
  return parameters.length ? `${storageType(column)}(${parameters.join(',')})` : null
}

/** `name(args)`, read as prisma-schema writes a function default: `{name, args}`; any other expression as `dbgenerated`. */
function functionDefault(expression: string): ContractJson {
  const [, name, inside] = /^([A-Za-z_]\w*)\((.*)\)$/su.exec(expression.trim()) ?? []
  // Arguments are split on commas only when none is quoted: any other expression is kept whole.
  if (name !== undefined && inside !== undefined && /^[^()'"\x60]*$/u.test(inside)) {
    const args = inside.trim() ? inside.split(',').map(argument => argument.trim()) : []
    return {name, args}
  }
  return {name: 'dbgenerated', args: [expression]}
}

function storedDefault(value: ColumnDefault): ContractJson {
  return value.kind === 'literal' ? value.value : functionDefault(value.expression)
}

/** What the client generates for a column (`uuidv4`, `cuid2`, `timestampNow`), keyed `namespace/table/column`. */
function generated(contract: Contract): Map<string, {onCreate?: Generator; onUpdate?: Generator}> {
  const result = new Map<string, {onCreate?: Generator; onUpdate?: Generator}>()
  for (const entry of contract.execution?.mutations?.defaults ?? []) {
    result.set(`${entry.ref.namespace}/${entry.ref.entry}/${entry.ref.field}`, {
      ...(entry.onCreate?.id === undefined ? {} : {onCreate: entry.onCreate}),
      ...(entry.onUpdate?.id === undefined ? {} : {onUpdate: entry.onUpdate}),
    })
  }
  return result
}

/** A client-generated default, as prisma-schema writes a function default, with the generator's parameters if any. */
function generatorDefault(generator: Generator): ContractJson {
  const {id = '', params} = generator
  return params === undefined ? {name: id, args: []} : {name: id, args: [], params: {...params}}
}

/** Adds each table and its columns, with each column's enum. */
export function addTables(context: ContractContext): void {
  const {contract} = context.analysis
  const clientDefaults = generated(contract)
  const provider = PROVIDERS[contract.target] ?? contract.target
  for (const [namespaceId, name, table] of tables(contract)) {
    const id = add(context, {
      id: tableId(contract, namespaceId, name),
      kind: 'table',
      label: name,
      data: {namespace: namespaceOf(contract, namespaceId), provider},
    })
    for (const [columnName, column] of Object.entries(table.columns)) {
      const enumeration = columnEnum(contract, column)
      const client = clientDefaults.get(`${namespaceId}/${name}/${columnName}`)
      let fallback: ContractJson = null
      if (client?.onCreate !== undefined) fallback = generatorDefault(client.onCreate)
      const value = column.default === undefined ? fallback : storedDefault(column.default)
      const columnItem = add(context, {
        id: columnId(contract, namespaceId, name, columnName),
        kind: 'column',
        label: columnName,
        data: {
          table: id,
          type: enumeration ?? storageType(column),
          nativeType: null,
          databaseType: enumeration === undefined ? databaseType(column) : null,
          nullable: column.nullable,
          list: column.many !== undefined,
          hasDefault: column.default !== undefined || client?.onCreate !== undefined,
          default: value,
          updatedAt: client?.onUpdate !== undefined,
        },
      })
      connect(context, 'contains', id, columnItem)
      if (enumeration !== undefined) connect(context, 'enum-type', columnItem, enumeration)
    }
  }
}
