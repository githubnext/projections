// nestjs-di's options: the definition's inputs, read once (`options`) into the typed `Options` a composition is built
// from. The only module of the library that reads the inputs, so no stage reads them while it runs; the check here is
// the one `withAnalysis` makes of options given by hand, so they're checked as the inputs are.
import type {ExtractorContext} from '@githubnext/projections-typescript-support/nestjs'

/** A definition, as far as nestjs-di reads it: its inputs. */
export type Definition = ExtractorContext['input']['projection']['definition']

/** Which registrations an extraction keeps: the application's (and the framework's it injects), or every one. */
export type Include = 'application' | 'all'

/** The definition's inputs that nestjs-di reads. */
export interface Options {
  /** The bootstrap file calling `NestFactory`; `src/main.ts`, or the one file that calls it, by default. */
  readonly entry?: string | undefined
  /** The root module as `<file>#<class>`, instead of the one the bootstrap file passes to `NestFactory`. */
  readonly module?: string | undefined
  /** The TypeScript configuration the sources compile with; the nearest to the root module by default. */
  readonly tsconfig?: string | undefined
  /** `application` (the default) or `all`. */
  readonly include?: Include | undefined
}

/** The values `inputs.include` takes. */
const INCLUDES: readonly string[] = ['application', 'all'] satisfies Include[]

/** The inputs `Options` holds, by name. */
const OPTION_INPUTS = ['entry', 'module', 'tsconfig', 'include'] as const

/** `value`, a string input's, if it's set: a nonempty string, or an error naming `key`, as the helper reads it. */
function nonempty(value: unknown, key: string): string | undefined {
  if (value === undefined) return undefined
  if (typeof value !== 'string' || !value.trim()) throw new Error(`inputs.${key} must be a nonempty string`)
  return value
}

/**
 * Options given, checked as their inputs are, in the order the built-in reads them: `include`, `module`, then `entry`
 * only when no `module` replaces it, and `tsconfig`. What `withAnalysis` reads given ones with.
 */
export function checkOptions(given: Options): Options {
  const include = nonempty(given.include, 'include')
  if (include !== undefined && !INCLUDES.includes(include)) throw new Error('inputs.include must be "application" or "all"')
  const module = nonempty(given.module, 'module')
  if (module === undefined) nonempty(given.entry, 'entry')
  nonempty(given.tsconfig, 'tsconfig')
  return given
}

/**
 * The options `definition`'s inputs give, failing as the built-in does on an invalid one (`checkOptions`): `include`
 * is `application` unless set, and `inputs.entry` is read only when no `inputs.module` replaces it.
 */
export function options(definition: Definition): Options {
  const given = definition.inputs ?? {}
  const {include = 'application', module, entry, tsconfig} = checkOptions(given)
  return {
    include,
    ...(module === undefined && entry !== undefined ? {entry} : {}),
    ...(module === undefined ? {} : {module}),
    ...(tsconfig === undefined ? {} : {tsconfig}),
  }
}

/**
 * `context` reading the inputs `chosen` names, as the request the application's loader reads: its definition's inputs
 * with `chosen` in place of their own. The definition's own options give `context` itself.
 */
export function withOptions(context: ExtractorContext, chosen: Options): ExtractorContext {
  const given = context.input.projection.definition.inputs ?? {}
  if (OPTION_INPUTS.every(name => given[name] === chosen[name])) return context
  const inputs = {...given}
  for (const name of OPTION_INPUTS) {
    const value = chosen[name]
    if (value === undefined) Reflect.deleteProperty(inputs, name)
    else inputs[name] = value
  }
  const definition = {...context.input.projection.definition, inputs}
  return {...context, input: {...context.input, projection: {...context.input.projection, definition}}}
}
