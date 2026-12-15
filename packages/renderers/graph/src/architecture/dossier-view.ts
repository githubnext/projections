// An architecture's card facts as its view draws them: each revision's whole graph, the controls the document offers,
// and each card's band for the facts the controls ask for.
import {useMemo} from 'react'
import type {Entity} from '@githubnext/projections-schemas'
import type {CardBand, CardBandRow, ComparisonModel, SummaryNoun} from '@githubnext/projections-renderer-kit'
import type {RendererControl} from '@githubnext/projections-renderer-sdk/protocol'
import {dossierBand, dossierFacts, dossierOf} from './dossier.js'
import {dossierGraph} from './dossier-graph.js'
import {dossierControls, dossierOptions, sourceLine} from './dossier-controls.js'

/**
 * The card facts of `whole`, the document, for the cards of `model`, the part of it laid out: the facts read each
 * revision's whole graph, as the reach view does, whatever the scope lays out. A card the view adds (`synthetic`) has
 * none. `band` is undefined while every fact is off.
 */
export function useDossier(
  whole: ComparisonModel,
  model: ComparisonModel,
  controls: Readonly<Record<string, unknown>>,
  synthetic: ReadonlySet<string>,
  noun: (kind: string) => SummaryNoun | undefined,
  locale: string | undefined,
  icons?: ReadonlyMap<string, string>,
): {controls: RendererControl[]; band: CardBand | undefined} {
  const graphs = useMemo(() => {
    const after = dossierGraph(whole.after)
    return {before: whole.mode === 'comparison' ? dossierGraph(whole.before) : after, after}
  }, [whole])
  const offered = useMemo(() => {
    const sourced = [graphs.before, graphs.after].some(graph =>
      [...graph.contained].some(id => (graph.entities.get(id)?.evidence?.length ?? 0) > 0),
    )
    return dossierControls(dossierFacts([graphs.before, graphs.after]), sourced)
  }, [graphs])
  const {runsIn, reaches, reachCalls, flags, flagCalls} = dossierOptions(controls)
  const band = useMemo(() => {
    if (!runsIn && !reaches && !flags) return undefined
    const options = {runsIn, reaches, reachCalls, flags, flagCalls}
    const graphOf = dossierOf([whole, model], graphs)
    const cache = new WeakMap<Entity, CardBandRow[]>()
    return (entity: Entity) => {
      if (synthetic.has(entity.id)) return []
      const known = cache.get(entity)
      if (known) return known
      const found = dossierBand(graphOf(entity), entity, options, noun, locale, icons)
      cache.set(entity, found)
      return found
    }
  }, [runsIn, reaches, reachCalls, flags, flagCalls, whole, model, graphs, synthetic, noun, locale, icons])
  return {controls: offered, band}
}

/**
 * The subtitle a card gets: the presentation's own (`given`), else, with **Source** on, its file and line, except on a
 * card the view adds (`synthetic`).
 */
export function withSource(
  given: ((entity: Entity) => string | undefined) | undefined,
  source: boolean,
  synthetic: ReadonlySet<string>,
): ((entity: Entity) => string | undefined) | undefined {
  if (!source) return given
  return (entity: Entity) => given?.(entity) ?? (synthetic.has(entity.id) ? undefined : sourceLine(entity))
}
