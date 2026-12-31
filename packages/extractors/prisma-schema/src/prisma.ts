// prisma-schema as the Node helper runs it: @githubnext/projections-prisma reading the project as the built-in does
// (`extractProject`: Prisma 5–7 schemas with the project's own Prisma, a Prisma 8 schema from the contract beside it),
// with the definition's `inputs.conventions` as the package's ready-made `tags()` stage (decision 0120).
import {Request, type ExtractorRequest} from '@githubnext/projections-sdk/extractor'
import type {Extraction} from '@githubnext/projections-sdk/schemas'
import {
  extractProject,
  PRISMA,
  revisionReader,
  schemaDefaults,
  tags,
  type ReadRevision,
  type SchemaOptions,
  type TagKind,
  type TagSpec,
} from '@githubnext/projections-prisma/schema/library'

/** What the built-in reads: the project's directory, its files, the definition's inputs and where packages are installed. */
export interface PrismaRun {
  readonly root: string
  readonly files: readonly string[]
  readonly inputs: Readonly<Record<string, unknown>>
  readonly checkout?: string | undefined
  readonly trusted: boolean
  /** The repository checkout, above which the project's Prisma is never resolved. */
  readonly checkoutRoot?: string | undefined
  /** Reads a file of the revision, as the SDK request reads it (`revisionReader`). */
  readonly read?: ReadRevision | undefined
  /** Whether a path, relative to the project, is the revision's, as the SDK request says. */
  readonly exists?: ((relative: string) => boolean) | undefined
}

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value)

/**
 * `inputs.conventions`' fields, which the CLI checked when the definition loaded, as `tags()` takes them: each data key
 * with the kinds it is drawn on and its tag.
 */
export function conventionTags(inputs: Readonly<Record<string, unknown>>): Record<string, TagSpec> {
  const fields = isRecord(inputs.conventions) ? inputs.conventions.fields : undefined
  const spec: Record<string, TagSpec> = {}
  if (!isRecord(fields)) return spec
  for (const [key, field] of Object.entries(fields)) {
    if (!isRecord(field) || !Array.isArray(field.on) || typeof field.tag !== 'string') continue
    // eslint-disable-next-line @typescript-eslint/no-unsafe-type-assertion -- the CLI checked each kind when the definition loaded; tags() checks them again
    spec[key] = {on: field.on as readonly TagKind[], tag: field.tag}
  }
  return spec
}

/**
 * The schema files the definition selects, as the reader takes them: `inputs.schemas`, else `inputs.schema`, each
 * one path or a list, as the built-in's Rust side checked them.
 */
function selection(inputs: Readonly<Record<string, unknown>>): SchemaOptions {
  const chosen = inputs.schemas ?? inputs.schema
  if (chosen === undefined) return {}
  else if (inputs.schemas === undefined && typeof chosen === 'string') return {schema: chosen}
  else return {schemas: (Array.isArray(chosen) ? chosen : [chosen]).filter(item => typeof item === 'string')}
}

/** Read the revision's Prisma schema as the built-in does: the package's default builds, with the definition's conventions. */
export async function collectPrisma(run: PrismaRun): Promise<Extraction> {
  const conventions = conventionTags(run.inputs)
  const schema = Object.keys(conventions).length
    ? (options: SchemaOptions) => schemaDefaults(options).after(PRISMA.TABLES, tags(conventions))
    : schemaDefaults
  return extractProject(run, selection(run.inputs), {schema})
}

/**
 * Read the revision the runner's `request` gives as the built-in does: its project's files through the SDK's request,
 * within `repository.scope` and the revision's own files, with the project's installed packages in `checkout`.
 */
export async function collectPrismaRequest(
  request: ExtractorRequest,
  checkout: string | undefined,
  checkoutRoot: string | undefined = checkout,
): Promise<Extraction> {
  const read = new Request(request)
  return collectPrisma({
    root: read.root,
    files: read.files(),
    inputs: read.inputs,
    checkout,
    checkoutRoot,
    trusted: read.trusted,
    read: revisionReader(read),
    exists: relative => read.exists(relative),
  })
}
