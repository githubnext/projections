// @githubnext/projections-prisma/schema: the Prisma 5–7 reader, beside the Prisma 8 contract reader (`@githubnext/projections-prisma`). It
// reads `.prisma` files with the project's own installed Prisma (its schema engine), and builds the same `database/v0`
// items, with the same IDs, as the built-in prisma-schema, through the same named stages as the contract reader.
export * from './library.ts'
export {SCHEMA_OPTIONS, schemaOptions} from './options.ts'
export {extractSchema} from './extract.ts'
export {runSchema} from './main.ts'
