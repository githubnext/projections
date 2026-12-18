// @githubnext/projections-prisma: a Projections extension for Prisma 8. It reads the data contract a Prisma 8 project commits
// (contract.json) and builds a `database/v0` extraction of its tables, columns, keys, indexes, foreign keys and enums.
// Its building blocks are public, so a team's own extension imports them and adds its conventions:
// - the reader, `read()`, and the typed contract it returns (`Contract`, `parseContract()`);
// - the default build, `defaults()`: named passes (`PASS_TABLES` and the rest) whose bodies are the `add*()` functions,
//   run by `build()`, with the IDs `tableId()`, `columnId()` and `enumId()` give;
// - the default entry point, `extract()`, which reads and builds an extraction, and `main()`, which runs it as an
//   extractor process (the request on stdin, the extraction on stdout).
export {Flow, Graph, Passes} from '@githubnext/projections-sdk/decomposition'
export type {Edge, Node, Pass} from '@githubnext/projections-sdk/decomposition'
export {EMIT_TIMEOUT_MS, MAX_CONTRACT_BYTES, NEWEST_FORMAT_VERSION} from './constants.ts'
export {parseContract} from './contract.ts'
export type {
  Column,
  ColumnDefault,
  Contract,
  ContractJson,
  DomainModel,
  DomainRelation,
  EntityRef,
  ExecutionDefault,
  ForeignKey,
  ForeignKeyEnd,
  Index,
  Key,
  NativeEnum,
  StorageNamespace,
  Table,
  ValueSet,
} from './contract.ts'
export {columnId, columnsKey, enumId, itemId, namespaceOf, percent, relationshipId, tableId} from './ids.ts'
export {add, connect, evidence, RESERVED, tables} from './items.ts'
export type {Analysis, ContractFlow} from './items.ts'
export {addEnums, addTables, columnEnum, databaseType, storageType} from './tables.ts'
export {addKeys, isDefaultName} from './keys.ts'
export type {KeyKind} from './keys.ts'
export {addForeignKeys, addManyToMany} from './relations.ts'
export {committed, contractOptions, emitted, read} from './read.ts'
export type {ContractContext, Options} from './read.ts'
export {
  absent,
  build,
  defaults,
  extract,
  LIMITATIONS,
  PASS_ENUMS,
  PASS_FOREIGN_KEYS,
  PASS_KEYS,
  PASS_MANY_TO_MANY,
  PASS_TABLES,
  SCHEMA,
} from './passes.ts'
export type {ContractPass, Extraction} from './passes.ts'
export {main} from './main.ts'
