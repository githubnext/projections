import path from 'node:path'
import type * as TypeScript from 'typescript'
import {
  inputs,
  loadTypeScript,
  projectFor,
  selectTypeScript,
  startDirectory,
  type ExtractorContext,
  type Json,
  type Project,
} from '@githubnext/projections-typescript-support/api'
import {inTurn} from '../turns.ts'

/** The definition's inputs that typescript-public-api reads, as the definition writes them. */
export interface Options {
  /** The tsconfig.json to read, relative to the project. */
  readonly tsconfig?: Json | undefined
  /** Several packages' tsconfig.json files, instead of `tsconfig`. */
  readonly tsconfigs?: Json | undefined
  /**
   * Source paths, a subpath-to-source map (`null` excludes a subpath, as in `exports`), or several packages' maps in
   * an array. Without them, each package's `exports`, or `types`.
   */
  readonly entrypoints?: Json | undefined
}

const OPTIONS = ['tsconfig', 'tsconfigs', 'entrypoints'] as const

/** The options a definition's inputs give. */
export function apiOptions(context: ExtractorContext): Options {
  const given = inputs(context)
  return Object.fromEntries(OPTIONS.flatMap(name => (given[name] === undefined ? [] : [[name, given[name]]])))
}

/** What typescript-public-api reads from a project once per run, before any stage draws its API. */
export interface Analysis {
  /** The project's own TypeScript compiler, which every node, type and checker here comes from. */
  readonly compiler: typeof TypeScript
  /** The project's packages, its checked programs and their errors, which are judged once the API is known. */
  readonly project: Project
  /** Whether `inputs.entrypoints` limit the programs to what they import. */
  readonly scoped: boolean
}

/** `context` reading the inputs `options` give, which its definition's inputs otherwise give. */
function configured(context: ExtractorContext, options: Options): ExtractorContext {
  const given = inputs(context)
  const rest = Object.fromEntries(Object.entries(given).filter(([name]) => !OPTIONS.some(option => option === name)))
  const chosen = Object.fromEntries(Object.entries(options).filter(([, value]) => value !== undefined)) as Record<string, Json>
  const definition = {...context.input.projection.definition, inputs: {...rest, ...chosen}}
  return {...context, input: {...context.input, projection: {...context.input.projection, definition}}}
}

/**
 * Load the project's programs with its own compiler, from the directory owning the selected configuration, as the
 * project's own build resolves it. Analyses and runs take turns, each with its project's own compiler (`compiler`):
 * use the facts in a stage, and don't start another analysis from one.
 */
export function analyze(context: ExtractorContext, options: Options = apiOptions(context)): Promise<Analysis> {
  return inTurn(() => analyzeNow(configured(context, options)))
}

/** `analyze`, in the current turn. */
export async function analyzeNow(context: ExtractorContext): Promise<Analysis> {
  const given = inputs(context)
  const configuration = given.tsconfig ?? (Array.isArray(given.tsconfigs) ? given.tsconfigs[0] : undefined)
  const start = startDirectory(context.toolchain, typeof configuration === 'string' ? path.posix.dirname(configuration) : undefined)
  const compiler = loadTypeScript(context.toolchain, start, context.extractor).ts
  selectTypeScript(compiler)
  const project = await projectFor(context, {api: true})
  return {compiler, project, scoped: given.entrypoints !== undefined}
}
