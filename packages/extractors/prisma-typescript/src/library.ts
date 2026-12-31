// @githubnext/projections-prisma/library: the contract reader's building blocks without its options' JSON Schema
// (TypeBox) and its entry points: the reader, which takes options already parsed, the default build and its stages, the
// IDs, and finding a Prisma 8 schema's contract. The package's main entry (./index.ts) is this, the options, `extract`
// and `run`. Projections' Node helper bundles this for the built-in prisma-schema.
export {Context, Graph, Pipeline} from '@githubnext/projections-sdk/extractor'
export type {Edge, Node, Stage} from '@githubnext/projections-sdk/extractor'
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
  Generator,
  ForeignKey,
  ForeignKeyEnd,
  Index,
  IndexColumn,
  Key,
  NativeEnum,
  OrderedIndexColumn,
  StorageNamespace,
  Table,
  ValueSet,
} from './contract.ts'
export {columnId, columnsKey, enumId, itemId, nameEveryNamespace, namespaceOf, percent, relationshipId, tableId, UNBOUND} from './ids.ts'
export {add, connect, evidence, RESERVED, tables} from './items.ts'
export type {Analysis, ContractContext} from './items.ts'
export {addEnums, addTables, columnEnum, databaseType, storageType} from './tables.ts'
export {addKeys, isDefaultName} from './keys.ts'
export type {KeyKind} from './keys.ts'
export {addForeignKeys, addManyToMany} from './relations.ts'
export {committed, contractRequest, emitted, read} from './read.ts'
export type {ContractRequest} from './read.ts'
export type {Options} from './options.ts'
export {
  absent,
  build,
  defaults,
  enumsStage,
  extractWith,
  foreignKeysStage,
  keysStage,
  LIMITATIONS,
  manyToManyStage,
  PRISMA,
  SCHEMA,
  tablesStage,
} from './pipeline.ts'
export type {ContractStage, Extraction} from './pipeline.ts'
export {contractBeside, isPrisma8, locateContract, prisma8Schemas} from './locate.ts'
export {isPreExported, readSnapshot, SNAPSHOT_AUTHORITY} from './snapshot.ts'
export {revisionReader, revisionText} from './revision.ts'
export type {ReadRevision} from './revision.ts'
export {PrismaFailure, prismaFailure} from './failure.ts'
export type {SnapshotRequest} from './snapshot.ts'
