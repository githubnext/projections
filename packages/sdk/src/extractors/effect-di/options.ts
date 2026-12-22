// effect-di's options: the definition's inputs, read once (`options`) into the typed `Options` a composition is built
// from. The only module of the library that reads the inputs, so no stage reads them while it runs; the check here is
// the one `analyze` makes of options given by hand, so they're checked as the inputs are.
import {strings, type ExtractorContext} from '@githubnext/projections-typescript-support/effect'

/** A definition, as far as effect-di reads it: its inputs. */
export type Definition = ExtractorContext['input']['projection']['definition']

/** The definition's inputs that effect-di reads. */
export interface Options {
  /** The TypeScript configuration to read, relative to the project; the project's `tsconfig.json` by default. */
  readonly tsconfig?: string | undefined
}

/**
 * The options `definition`'s inputs give, failing as the built-in does on an invalid one: `inputs.tsconfig` must be a
 * nonempty string.
 */
export function options(definition: Definition): Options {
  const {tsconfig} = definition.inputs ?? {}
  return tsconfig === undefined ? {} : {tsconfig: checkedTsconfig(tsconfig)}
}

/** `tsconfig`, checked as `inputs.tsconfig` is: a nonempty string. */
function checkedTsconfig(tsconfig: unknown): string {
  const [checked = ''] = strings([tsconfig], 'inputs.tsconfig')
  return checked
}

/** Options given, checked as their inputs are (`options`): what `analyze` reads given ones with. */
export function checkOptions(given: Options): Options {
  if (given.tsconfig !== undefined) checkedTsconfig(given.tsconfig)
  return given
}

/**
 * `context` reading the configuration `chosen` names, as the request the project's helpers read: its definition's
 * inputs with `chosen` in place of their own. The definition's own options give `context` itself.
 */
export function withOptions(context: ExtractorContext, chosen: Options): ExtractorContext {
  const {tsconfig: given, ...rest} = context.input.projection.definition.inputs ?? {}
  if (given === chosen.tsconfig) return context
  const definition = {
    ...context.input.projection.definition,
    inputs: chosen.tsconfig === undefined ? rest : {...rest, tsconfig: chosen.tsconfig},
  }
  return {...context, input: {...context.input, projection: {...context.input.projection, definition}}}
}
