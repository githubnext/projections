// prisma-schema as the Node helper runs it: @githubnext/projections-prisma reading the project as the built-in does
// (`extractProject`: Prisma 5–7 schemas with the project's own Prisma, a Prisma 8 schema from the contract beside it),
// with the definition's `inputs.conventions` as the package's ready-made `tags()` stage (decision 0117).
import type {Extraction} from '@githubnext/projections-sdk/schemas'
import {
  extractProject,
  PRISMA,
  schemaDefaults,
  tags,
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

/** The schema files `inputs.schema` and `inputs.schemas` select, as the reader takes them. */
function selection(inputs: Readonly<Record<string, unknown>>): SchemaOptions {
  const schemas = Array.isArray(inputs.schemas) ? inputs.schemas.filter(item => typeof item === 'string') : undefined
  return {
    ...(typeof inputs.schema === 'string' ? {schema: inputs.schema} : {}),
    ...(schemas !== undefined && schemas.length > 0 ? {schemas} : {}),
  }
}

/** Read the revision's Prisma schema as the built-in does: the package's default builds, with the definition's conventions. */
export async function collectPrisma(run: PrismaRun): Promise<Extraction> {
  const conventions = conventionTags(run.inputs)
  const schema = Object.keys(conventions).length
    ? (options: SchemaOptions) => schemaDefaults(options).after(PRISMA.TABLES, tags(conventions))
    : schemaDefaults
  return extractProject(run, selection(run.inputs), {schema})
}
