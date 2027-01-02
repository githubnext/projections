// Where a Prisma 8 schema's contract is: Prisma 8 schema files (marked `// use prisma-8`) are read from the contract
// Prisma emits from them, which the project commits. prisma-schema finds it the same way.
import {PrismaFailure} from './failure.ts'

/** The contract's file name when Prisma writes it for a folder of schema files, or to a configured `output` folder. */
const CONTRACT = 'contract.json'

/** Folders whose contracts are Prisma's own (migration snapshots) or installed packages', never the project's. */
const NOT_THE_PROJECTS: ReadonlySet<string> = new Set(['node_modules', 'migrations'])

/**
 * Whether Prisma treats a schema source as Prisma 8: its first line is `// use prisma-8`, or the legacy
 * `// use prisma-next`, as Prisma's own CLI reads it.
 */
export function isPrisma8(source: string): boolean {
  return /^\s*\/\/ *use +prisma-(?:8|next)(?:\s|$)/u.test(source)
}

/**
 * Where Prisma writes the contract of `schema` without an `output` in its config: beside it, with its extension `.json`
 * (`prisma/contract.prisma` is `prisma/contract.json`), or the folder's `contract.json`.
 */
export function contractBeside(schema: string): readonly [string, string] {
  const slash = schema.lastIndexOf('/')
  const folder = slash < 0 ? '' : schema.slice(0, slash + 1)
  const file = schema.slice(slash + 1)
  const dot = file.lastIndexOf('.')
  const stem = dot < 0 ? file : file.slice(0, dot)
  return [`${folder}${stem}.json`, `${folder}${CONTRACT}`]
}

/** Whether `file` may be the project's contract: a `contract.json` outside migrations and installed packages. */
function isCandidate(file: string): boolean {
  const segments = file.split('/')
  return segments.at(-1) === CONTRACT && !segments.some(segment => NOT_THE_PROJECTS.has(segment))
}

/** A failure the built-in reports: its summary, and the first error at the schema file it names. */
function failure(summary: string, at: string, detail: string): PrismaFailure {
  return new PrismaFailure(summary, {path: at, message: detail})
}

/**
 * The contract the Prisma 8 schema files `marked` are emitted to, among the revision's `files`: the one beside them that
 * Prisma writes by default, else the revision's only `contract.json` (one a config's `output` put elsewhere). Fails when
 * the revision has none, or when the files have contracts of their own.
 */
export function locateContract(files: readonly string[], marked: readonly string[], exists?: (relative: string) => boolean): string {
  const [first = ''] = marked
  const listed = new Set(files)
  // A schema above the project (`../shared/schema.prisma`) has its contract beside it, which only the request can see.
  const present = (path: string): boolean => listed.has(path) || (path.startsWith('../') && exists?.(path) === true)
  const found = [
    ...new Set(
      marked.flatMap(schema =>
        contractBeside(schema)
          .filter(path => present(path))
          .slice(0, 1),
      ),
    ),
  ].toSorted()
  if (found.length > 1) {
    throw failure(
      'Several Prisma 8 schemas, each with its own contract, are read as one: name the one to read with inputs.schema',
      first,
      `Their contracts are ${found.join(', ')}`,
    )
  }
  const [beside] = found
  if (beside !== undefined) return beside
  const candidates = files.filter(isCandidate)
  const [only] = candidates
  if (candidates.length === 1 && only !== undefined) return only
  throw failure(
    "A Prisma 8 schema is read from the contract Prisma emits from it, which the revision doesn't have: run `prisma contract emit` and commit the contract.json it writes",
    first,
    `This file opts into Prisma 8, and its contract, ${contractBeside(first)[0]}, isn't committed`,
  )
}

/**
 * The Prisma 8 schemas among schema files read together: every one, or none. Fails when some are and some aren't, since
 * they would be read as one schema.
 */
export function prisma8Schemas(sources: readonly (readonly [path: string, source: string])[]): string[] {
  const marked = sources.filter(([, source]) => isPrisma8(source)).map(([file]) => file)
  const [first] = marked
  const other = sources.find(([, source]) => !isPrisma8(source))
  if (first !== undefined && other !== undefined) {
    throw failure(
      'Prisma 8 and earlier Prisma schema files are read as one: name the schema to read with inputs.schema',
      other[0],
      `This file isn't Prisma 8, and ${first} is`,
    )
  }
  return marked
}
