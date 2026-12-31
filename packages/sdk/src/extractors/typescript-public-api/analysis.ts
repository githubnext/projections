import path from 'node:path'
import type * as TypeScript from 'typescript'
import {
  loadTypeScript,
  projectFor,
  selectTypeScript,
  startDirectory,
  type ExtractorContext,
  type Project,
} from '@githubnext/projections-typescript-support/api'
import {revisionReader} from '../revision-reader.ts'
import {inTurn} from '../turns.ts'
import {options as optionsOf, withOptions, type Options} from './options.ts'

/** What typescript-public-api reads from a project once per run, before any stage draws its API. */
export interface Analysis {
  /** The project's own TypeScript compiler, which every node, type and checker here comes from. */
  readonly compiler: typeof TypeScript
  /** The project's packages, its checked programs and their errors, which are judged once the API is known. */
  readonly project: Project
  /** Whether `inputs.entrypoints` limit the programs to what they import. */
  readonly scoped: boolean
}

/**
 * Load the project's programs with its own compiler, from the directory owning the selected configuration, as the
 * project's own build resolves it, with the inputs `options` give (by default, the definition's): the project's reader
 * checks them as it reads them, as it checks the definition's. Analyses and runs take turns, each with its project's own
 * compiler (`compiler`): use the facts in a stage, and don't start another analysis from one.
 */
export function analyze(context: ExtractorContext, options?: Options): Promise<Analysis> {
  const chosen = options ?? optionsOf(context.input.projection.definition)
  return inTurn(() => analyzeNow(context, chosen))
}

/** `analyze`, in the current turn, with `options`. */
export async function analyzeNow(context: ExtractorContext, options: Options): Promise<Analysis> {
  const configuration = options.tsconfig ?? (Array.isArray(options.tsconfigs) ? options.tsconfigs[0] : undefined)
  const start = startDirectory(context.toolchain, typeof configuration === 'string' ? path.posix.dirname(configuration) : undefined)
  const compiler = loadTypeScript(context.toolchain, start, context.extractor).ts
  selectTypeScript(compiler)
  const project = await projectFor(withOptions(context, options), {api: true, reader: revisionReader(context)})
  return {compiler, project, scoped: options.entrypoints !== undefined}
}
