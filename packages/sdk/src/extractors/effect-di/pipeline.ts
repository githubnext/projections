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
import {Context, Pipeline, type Stage, stageNames} from '../../extractor/pipeline.ts'
import {analyze, effectOptions, type Analysis, type Options} from './analysis.ts'
import {declare, register, RESERVED, type EffectContext} from './registry.ts'
import {inTurn} from '../turns.ts'

/** A named step of effect-di's composition. */
export type EffectStage = Stage<Analysis>

/** effect-di's stage names, each `effect-di/` and the stage's own name. */
export const EFFECT_DI = stageNames('effect-di', {
  /** Draws a service for each tag the project declares. A stage that needs every declared service goes after it. */
  SERVICES: 'services',
  /** Draws what each `Effect.provide` builds. */
  PROVISIONS: 'provisions',
  /** Draws what each named Layer nothing else provides builds. */
  LAYERS: 'layers',
})

/** The extraction's schema and vocabulary. */
export const SCHEMA = 'architecture/v0'
/** The vocabulary identifier used by effect-di's output schema. */
export const VOCABULARY = 'dependency-injection/v0'

const services: EffectStage = {
  name: EFFECT_DI.SERVICES,
  run(context: EffectContext) {
    for (const tag of context.analysis.tags) declare(context, tag)
  },
}

const provisions: EffectStage = {
  name: EFFECT_DI.PROVISIONS,
  run(context: EffectContext) {
    for (const root of context.analysis.provisions) register(context, root)
  },
}

const layers: EffectStage = {
  name: EFFECT_DI.LAYERS,
  run(context: EffectContext) {
    for (const root of context.analysis.layers) register(context, root)
  },
}

/** effect-di's default composition. No input changes its stages yet; `options` keeps the shape a composition takes. */
export function defaults(_options: Options = {}): Pipeline<Analysis> {
  return new Pipeline([services, provisions, layers])
}

/** Run a composition over one analysis: the extraction, with what didn't resolve as warnings beside it. */
export function run(analysis: Analysis, pipeline: Pipeline<Analysis>): Promise<Warned<Extraction>> {
  return inTurn(async () => {
    selectTypeScript(analysis.compiler)
    return runNow(analysis, pipeline)
  })
}

async function runNow(analysis: Analysis, pipeline: Pipeline<Analysis>): Promise<Warned<Extraction>> {
  const context = new Context<Analysis>(analysis, RESERVED)
  await pipeline.run(context)
  const entities: Entity[] = context.graph.entities()
  const relationships: Relationship[] = context.graph.relationships()
  const result: Extraction = {
    ...extraction(SCHEMA, entities, relationships, {ecosystem: 'effect', ...context.metadata}),
    vocabularies: [VOCABULARY],
  }
  const warnings = unresolvedWarnings(analysis.project, analysis.unresolved)
  return warnings.length ? {...result, warnings} : result
}

/** Analyze and run: `compose` gets the definition's options and returns the composition, the default one unless given. */
export async function extract(
  context: ExtractorContext,
  compose: (options: Options) => Pipeline<Analysis> = defaults,
): Promise<Warned<Extraction>> {
  const options = effectOptions(context)
  return run(await analyze(context, options), compose(options))
}
