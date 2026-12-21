// typescript-public-api's options: the definition's inputs, read once (`options`) into the `Options` a composition is
// built from, as the definition writes them. The only module of the library that reads the inputs, so no stage reads
// them while it runs. The project's reader (`projectFor`) checks them as it reads them, as the built-in always has, so
// options given by hand reach it in the request `withOptions` builds, checked by the same code at the same point.
import type {ExtractorContext, Json} from '@githubnext/projections-typescript-support/api'

/** A definition, as far as typescript-public-api reads it: its inputs. */
export type Definition = ExtractorContext['input']['projection']['definition']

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

/** The inputs `Options` holds, by name. */
const OPTION_INPUTS = ['tsconfig', 'tsconfigs', 'entrypoints'] as const

/** The options `definition`'s inputs give: those it sets. */
export function options(definition: Definition): Options {
  const given = definition.inputs ?? {}
  return Object.fromEntries(OPTION_INPUTS.flatMap(name => (given[name] === undefined ? [] : [[name, given[name]]])))
}

/**
 * `context` reading the inputs `chosen` give, as the request the project's reader reads: its definition's inputs with
 * `chosen` in place of their own. The definition's own options give `context` itself.
 */
export function withOptions(context: ExtractorContext, chosen: Options): ExtractorContext {
  const given = context.input.projection.definition.inputs ?? {}
  if (OPTION_INPUTS.every(name => given[name] === chosen[name])) return context
  const rest = Object.fromEntries(Object.entries(given).filter(([name]) => !OPTION_INPUTS.some(option => option === name)))
  const set = Object.fromEntries(Object.entries(chosen).filter(([, value]) => value !== undefined)) as Record<string, Json>
  const definition = {...context.input.projection.definition, inputs: {...rest, ...set}}
  return {...context, input: {...context.input, projection: {...context.input.projection, definition}}}
}
