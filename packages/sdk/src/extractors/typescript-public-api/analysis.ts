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
import {inTurn} from '../turns.ts'
import {options as optionsOf, withOptions, type Options} from './options.ts'

/**
 * How typescript-public-api reads a project. `checked` (the default) type-checks every program as a whole and fails the
 * extraction on an error in a file that declares the API or a type it uses that didn't resolve. `syntax-first` reads
 * exports, declarations and the types they write from their syntax, asks the checker only what syntax can't say
 * (inferred types, what a re-export or alias resolves to), and marks a type it can't resolve on the declaration that
 * uses it, with a limitation, rather than failing: only an entry point that can't be found or parsed fails it
 * (docs/design/typescript-public-api-syntax-first.md).
 */
export const ANALYSIS = {checked: 'checked', syntaxFirst: 'syntax-first'} as const

/** One of the ways typescript-public-api reads a project (`ANALYSIS`). */
export type AnalysisMode = (typeof ANALYSIS)[keyof typeof ANALYSIS]

/** What typescript-public-api reads from a project once per run, before any stage draws its API. */
export interface Analysis {
  /** The project's own TypeScript compiler, which every node, type and checker here comes from. */
  readonly compiler: typeof TypeScript
  /** The project's packages, its checked programs and their errors, which are judged once the API is known. */
  readonly project: Project
  /** Whether `inputs.entrypoints` limit the programs to what they import. */
  readonly scoped: boolean
  /** How the project was read: checked as a whole, or syntax first (`ANALYSIS`). */
  readonly mode: AnalysisMode
}

/**
 * Load the project's programs with its own compiler, from the directory owning the selected configuration, as the
 * project's own build resolves it, with the inputs `options` give (by default, the definition's): the project's reader
 * checks them as it reads them, as it checks the definition's. Analyses and runs take turns, each with its project's own
 * compiler (`compiler`): use the facts in a stage, and don't start another analysis from one. `mode` says how to read
 * it (`ANALYSIS`), `checked` unless given.
 */
export function analyze(context: ExtractorContext, options?: Options, mode: AnalysisMode = ANALYSIS.checked): Promise<Analysis> {
  const chosen = options ?? optionsOf(context.input.projection.definition)
  return inTurn(() => analyzeNow(context, chosen, mode))
}

/** `analyze`, in the current turn, with `options`. */
export async function analyzeNow(context: ExtractorContext, options: Options, mode: AnalysisMode = ANALYSIS.checked): Promise<Analysis> {
  const configuration = options.tsconfig ?? (Array.isArray(options.tsconfigs) ? options.tsconfigs[0] : undefined)
  const start = startDirectory(context.toolchain, typeof configuration === 'string' ? path.posix.dirname(configuration) : undefined)
  const compiler = loadTypeScript(context.toolchain, start, context.extractor).ts
  selectTypeScript(compiler)
  const project = await projectFor(withOptions(context, options), {api: true, check: mode === ANALYSIS.checked})
  return {compiler, project, scoped: options.entrypoints !== undefined, mode}
}
