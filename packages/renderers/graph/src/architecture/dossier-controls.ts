// The controls for an architecture's card facts (see `dossierBadges`): each offered when a revision can say it, and off
// until the definition presets it in `presentation.rendererOptions` or a reader turns it on.
import type {Entity} from '@githubnext/projections-schemas'
import type {RendererControl} from '@githubnext/projections-renderer-sdk/protocol'
import {defaultFlagCalls, defaultReachCalls, factCallLimit} from '../constants.js'
import type {DossierFacts, DossierOptions} from './dossier.js'

const group = {group: 'cards', groupLabel: 'Cards'}

/** The card fact controls a document offers: Source when a component names its source, and the facts it can say. */
export function dossierControls(facts: DossierFacts, sourced: boolean): RendererControl[] {
  const controls: RendererControl[] = []
  if (sourced) {
    controls.push({
      id: 'source',
      label: 'Source',
      description: "Show each component's file and line under its name",
      type: 'toggle',
      ...group,
      default: false,
    })
  }
  if (facts.runsIn) {
    controls.push({
      id: 'runsIn',
      label: 'Runs in',
      description: 'Show the nearest entry point whose flows run each component, and how many more do',
      type: 'toggle',
      ...group,
      default: false,
    })
  }
  if (facts.reaches) {
    controls.push(
      {
        id: 'reaches',
        label: 'Reaches',
        description: 'Show the outside systems each component reaches within a few calls',
        type: 'toggle',
        ...group,
        default: false,
      },
      {
        id: 'reachCalls',
        label: 'Reach within',
        description: 'How many calls away Reaches looks for an outside system',
        type: 'range',
        ...group,
        min: 1,
        max: factCallLimit,
        step: 1,
        default: defaultReachCalls,
        unit: 'calls',
      },
    )
  }
  if (facts.flags) {
    controls.push(
      {
        id: 'flags',
        label: 'Flags',
        description: 'Show the feature flags each component or its callers check',
        type: 'toggle',
        ...group,
        default: false,
      },
      {
        id: 'flagCalls',
        label: 'Flags within',
        description: 'How many calls up Flags looks for a caller that checks a flag',
        type: 'range',
        ...group,
        min: 0,
        max: factCallLimit,
        step: 1,
        default: defaultFlagCalls,
        unit: 'calls',
      },
    )
  }
  return controls
}

/** A whole number of calls from a control's value, within `0`–`factCallLimit`, else `fallback`. */
function callsOf(value: unknown, fallback: number): number {
  return typeof value === 'number' && Number.isFinite(value) ? Math.min(factCallLimit, Math.max(0, Math.round(value))) : fallback
}

/** The facts the controls' values ask for. */
export function dossierOptions(controls: Readonly<Record<string, unknown>>): DossierOptions {
  return {
    runsIn: controls.runsIn === true,
    reaches: controls.reaches === true,
    reachCalls: callsOf(controls.reachCalls, defaultReachCalls),
    flags: controls.flags === true,
    flagCalls: callsOf(controls.flagCalls, defaultFlagCalls),
  }
}

/** A component's file and line from its first source evidence (`orders.go:42`), or nothing without one. */
export function sourceLine(entity: Entity): string | undefined {
  const evidence = entity.evidence?.find(item => item.kind === 'source' && typeof item.source === 'string')
  if (!evidence?.source) return undefined
  const file = evidence.source.split('/').at(-1)
  const line = evidence.location?.line
  return typeof line === 'number' ? `${file}:${line}` : file
}
