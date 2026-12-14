import {
  extraction,
  selectTypeScript,
  unresolvedWarnings,
  type Entity,
  type Extraction,
  type ExtractorContext,
  type Relationship,
  type Warned,
} from '@githubnext/projections-typescript-support/effect'
import {Flow, Passes, type Pass} from '../../decomposition.ts'
import {analyze, effectOptions, type Analysis, type Options} from './analysis.ts'
import {declare, register, RESERVED, type EffectFlow} from './registry.ts'
import {inTurn} from '../turns.ts'

/** A named step of effect-di's composition. */
export type EffectPass = Pass<Analysis>

/** Draws a service for each tag the project declares. A pass that needs every declared service goes after it. */
export const PASS_SERVICES = 'services'
/** Draws what each `Effect.provide` builds. */
export const PASS_PROVISIONS = 'provisions'
/** Draws what each named Layer nothing else provides builds. */
export const PASS_LAYERS = 'layers'

/** The extraction's schema and vocabulary. */
export const SCHEMA = 'architecture/v0'
/** The vocabulary identifier used by effect-di's output schema. */
export const VOCABULARY = 'dependency-injection/v0'

const services: EffectPass = {
  name: PASS_SERVICES,
  run(flow: EffectFlow) {
    for (const tag of flow.analysis.tags) declare(flow, tag)
  },
}

const provisions: EffectPass = {
  name: PASS_PROVISIONS,
  run(flow: EffectFlow) {
    for (const root of flow.analysis.provisions) register(flow, root)
  },
}

const layers: EffectPass = {
  name: PASS_LAYERS,
  run(flow: EffectFlow) {
    for (const root of flow.analysis.layers) register(flow, root)
  },
}

/** effect-di's default composition. No input changes its passes yet; `options` keeps the shape a composition takes. */
export function defaults(_options: Options = {}): Passes<Analysis> {
  return new Passes([services, provisions, layers])
}

/** Run a composition over one analysis: the extraction, with what didn't resolve as warnings beside it. */
export function run(analysis: Analysis, passes: Passes<Analysis>): Promise<Warned<Extraction>> {
  return inTurn(async () => {
    selectTypeScript(analysis.compiler)
    return runNow(analysis, passes)
  })
}

async function runNow(analysis: Analysis, passes: Passes<Analysis>): Promise<Warned<Extraction>> {
  const flow = new Flow<Analysis>(analysis, RESERVED)
  await passes.run(flow)
  const entities: Entity[] = flow.graph.entities()
  const relationships: Relationship[] = flow.graph.relationships()
  const result: Extraction = {
    ...extraction(SCHEMA, entities, relationships, {ecosystem: 'effect', ...flow.metadata}),
    vocabularies: [VOCABULARY],
  }
  const warnings = unresolvedWarnings(analysis.project, analysis.unresolved)
  return warnings.length ? {...result, warnings} : result
}

/** Analyze and run: `compose` gets the definition's options and returns the composition, the default one unless given. */
export async function extract(
  context: ExtractorContext,
  compose: (options: Options) => Passes<Analysis> = defaults,
): Promise<Warned<Extraction>> {
  const options = effectOptions(context)
  return run(await analyze(context, options), compose(options))
}
