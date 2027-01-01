// A Prisma project's schema files, whichever generation they are: Prisma 5–7 schemas read by the project's own Prisma,
// or a Prisma 8 schema (marked `// use prisma-8`) read from the contract Prisma emits from it, which the project
// commits. This is how prisma-schema reads a project.
import type {Pipeline} from '@githubnext/projections-sdk/extractor'
import type {Extraction} from '@githubnext/projections-sdk/schemas'
import type {Analysis} from '../items.ts'
import {locateContract, prisma8Schemas} from '../locate.ts'
import type {Options} from '../options.ts'
import {defaults, extractWith} from '../pipeline.ts'
import {readSnapshot} from '../snapshot.ts'
import type {SchemaEngine} from './engine.ts'
import type {SchemaOptions} from './options.ts'
import {absentSchema, buildSchema, schemaDefaults, withMissing} from './pipeline.ts'
import {readFiles, readSchemaFiles, schemaFiles, type SchemaAnalysis, type SchemaRequest} from './read.ts'

/** What reads a project: the revision, its inputs and where its packages are installed. */
export interface ProjectRequest extends SchemaRequest {
  /**
   * Ignored: every run is trusted.
   *
   * @deprecated Ignored: every run is trusted, as Projections runs a repository's projections as a test runner runs its
   * tests; removed in 0.19.0 (deprecations: prisma-library-trust)
   */
  readonly trusted?: boolean
}

/** The builds `extractProject` composes: one for each reader, each the reader's default unless given. */
export interface ProjectBuilds {
  /** The Prisma 5–7 reader's build, from the definition's options. */
  readonly schema?: (options: SchemaOptions) => Pipeline<SchemaAnalysis>
  /** The Prisma 8 contract reader's build, from the options it reads the contract with. */
  readonly contract?: (options: Options) => Pipeline<Analysis>
}

/**
 * Read a Prisma project as prisma-schema does: the schema files `options` select (`schemaFiles`), or the snapshot
 * `options.snapshot` names. Prisma 8 schema files are read from the contract beside them (`locateContract`) with the
 * contract reader; any others with the project's own Prisma. A revision without schema files is absent. Schema files
 * of both generations read together fail, as do Prisma 8 schemas whose contract isn't committed.
 */
export async function extractProject(
  request: ProjectRequest,
  options: SchemaOptions,
  builds: ProjectBuilds = {},
  engine?: SchemaEngine,
): Promise<Extraction> {
  const schema = (builds.schema ?? schemaDefaults)(options)
  if (options.snapshot !== undefined) return readSnapshot(request, options.snapshot)
  const selected = schemaFiles(request, options)
  if (!selected.files.length) return absentSchema(selected.missing)
  const files = readSchemaFiles(request, options)
  const marked = prisma8Schemas(files)
  if (marked.length) {
    const contract = locateContract(request.files, marked, request.exists)
    const built = await extractWith(request, {contract}, builds.contract ?? defaults)
    return withMissing(built, options, selected.missing)
  }
  const analysis = readFiles(request, files, engine)
  if (analysis === undefined) throw new Error('The revision has no Prisma schema files')
  return withMissing(await buildSchema(analysis, schema), options, selected.missing)
}
