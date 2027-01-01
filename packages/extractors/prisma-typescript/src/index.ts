// @githubnext/projections-prisma: a Projections extractor for Prisma. It reads the data contract a Prisma 8 project commits
// (contract.json) and builds a `database/v0` extraction of its tables, columns, keys, indexes, foreign keys and enums.
// Its building blocks are public, so a team's own extractor imports them and adds its conventions:
// - the reader, `read()`, and the typed contract it returns (`Contract`, `parseContract()`);
// - the default build, `defaults()`: named stages (`PRISMA.TABLES` and the rest), each made by its factory
//   (`tablesStage()` and the rest) from an `add*()` function, run by `build()`, with the IDs `tableId()`, `columnId()`
//   and `enumId()` give;
// - the default entry point, `extract()`, which reads and builds an extraction, and `run()`, which runs it as an
//   extractor process (the request on stdin, the extraction on stdout).
export * from './library.ts'
export {CONTRACT_OPTIONS, contractOptions} from './options.ts'
export {extract} from './extract.ts'
export {run} from './main.ts'
