// The default build's foreign keys and many-to-many relations.
import type {Contract, DomainModel, ForeignKey} from './contract.ts'
import {columnId, columnsKey, itemId, tableId} from './ids.ts'
import {add, connect, tables, type ContractContext} from './items.ts'

/** Prisma 7's spelling of a referential action, as prisma-schema writes it. */
const ACTIONS: Readonly<Record<string, string>> = {
  cascade: 'Cascade',
  restrict: 'Restrict',
  noAction: 'NoAction',
  setNull: 'SetNull',
  setDefault: 'SetDefault',
}

/** The action a contract leaves out: it serializes none for the SQL default, `noAction` (Prisma's ADR 166). */
const DEFAULT_ACTION = 'noAction'

function action(value: string | undefined): string {
  const effective = value ?? DEFAULT_ACTION
  return ACTIONS[effective] ?? effective
}

function addForeignKey(context: ContractContext, key: ForeignKey): void {
  const {contract} = context.analysis
  const {source, target} = key
  const owner = tableId(contract, source.namespaceId, source.tableName)
  const referenced = tableId(contract, target.namespaceId, target.tableName)
  const constraint = add(context, {
    id: itemId('constraint', owner, 'foreign-key', columnsKey(source.columns), referenced),
    kind: 'constraint',
    label: `foreign-key (${source.columns.join(', ')})`,
    data: {
      table: owner,
      type: 'foreign-key',
      columns: [...source.columns],
      target: referenced,
      references: [...target.columns],
      onDelete: action(key.onDelete),
      onUpdate: action(key.onUpdate),
    },
  })
  connect(context, 'contains', owner, constraint)
  connect(context, 'references', constraint, referenced)
  source.columns.forEach((column, index) => {
    const from = columnId(contract, source.namespaceId, source.tableName, column)
    connect(context, 'constrains', constraint, from)
    const reference = target.columns[index]
    if (reference !== undefined) {
      connect(context, 'foreign-key', from, columnId(contract, target.namespaceId, target.tableName, reference), constraint)
    }
  })
}

/** Adds each foreign key, the columns it constrains and the columns they reference. */
export function addForeignKeys(context: ContractContext): void {
  for (const [, , table] of tables(context.analysis.contract)) {
    for (const key of table.foreignKeys ?? []) addForeignKey(context, key)
  }
}

/** Each domain model, by namespace and name. */
function models(contract: Contract): Map<string, DomainModel> {
  const result = new Map<string, DomainModel>()
  for (const [namespace, entries] of Object.entries(contract.domain?.namespaces ?? {})) {
    for (const [name, model] of Object.entries(entries.models ?? {})) result.set(`${namespace}/${name}`, model)
  }
  return result
}

/** The relation name a join table stands for: Prisma names an implicit one's table `_<relation>`. */
function relationName(joinTable: string): string {
  return joinTable.startsWith('_') ? joinTable.slice(1) : joinTable
}

/**
 * Adds each many-to-many relation between two tables, once for both of its sides, with its join table (which the tables
 * stage adds, since the database has it).
 */
export function addManyToMany(context: ContractContext): void {
  const {contract} = context.analysis
  const all = models(contract)
  for (const [key, model] of all) {
    const namespace = key.slice(0, key.indexOf('/'))
    for (const {cardinality, to, through} of Object.values(model.relations ?? {})) {
      const target = to === undefined ? undefined : all.get(`${to.namespace}/${to.model}`)
      if (cardinality !== 'N:M' || !to || !through || !model.storage?.table || !target?.storage?.table) continue
      const [first, second] = [
        tableId(contract, model.storage.namespaceId ?? namespace, model.storage.table),
        tableId(contract, target.storage.namespaceId ?? to.namespace, target.storage.table),
      ].toSorted()
      if (first === undefined || second === undefined) continue
      const joinTable = tableId(contract, through.namespaceId, through.table)
      connect(context, 'many-to-many', first, second, relationName(through.table), {through: joinTable})
    }
  }
}
