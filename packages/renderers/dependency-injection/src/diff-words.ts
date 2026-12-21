import {cardTextMetrics, statusIcons, statusParts, svgStatusWidth, type StatusPart} from '@githubnext/projections-renderer-kit'
import type {DiDependencyChange, DiDiffUnit} from './diff-model.js'
import {diMetrics} from './geometry.js'
import {facetListWords, facetNouns, type DiFacetChange} from './facets.js'
import {listingWords, type RegistrationRow} from './registrations.js'

/** Each link kind's words as they start a line, singular and plural: "Dependency added", "Aliases removed". */
const linkLabels: Record<DiDependencyChange['kind'], [string, string]> = {
  dependency: ['Dependency', 'Dependencies'],
  'runtime resolution': ['Runtime resolution', 'Runtime resolutions'],
  alias: ['Alias', 'Aliases'],
}

/** The facets a card names as changed, in words: "Lifetime changed", "Lifetime and implementation changed". */
export function facetWords(facets: readonly DiFacetChange[], dependencies = false): string | undefined {
  if (!facets.length) return undefined
  const nouns = [...facetListWords(facets), ...(dependencies ? ['dependencies'] : [])]
  const last = nouns.at(-1) ?? ''
  const listed = nouns.length > 1 ? `${nouns.slice(0, -1).join(', ')} and ${last}` : last
  return `${listed} changed`
}

/** The links a card gained or lost, in words: "Dependency added", "Runtime resolutions removed", "Dependencies changed". */
export function dependencyWords(dependencies: readonly DiDependencyChange[]): string {
  const kinds = new Set(dependencies.map(item => item.kind))
  const [kind] = kinds
  const [singular, plural] = linkLabels[kinds.size === 1 && kind !== undefined ? kind : 'dependency']
  const changes = new Set(dependencies.map(item => item.change))
  const [only] = changes
  const change = changes.size === 1 && only !== undefined ? only : 'changed'
  return `${dependencies.length > 1 || change === 'changed' ? plural : singular} ${change}`
}

/** A facet change for assistive technology: "lifetime changed, was Scoped, now Singleton". */
export const facetSpeech = (facet: DiFacetChange) => `${facetNouns[facet.facet][0]} changed, was ${facet.before}, now ${facet.after}`
/** A link change for assistive technology: "dependency added: IClock". */
export const dependencySpeech = (dependency: DiDependencyChange) => `${dependency.kind} ${dependency.change}: ${dependency.name}`

/**
 * The status words in a card's footer: what changed about it, or the comparison's own word when that is more than
 * its footer band holds (the card shows each change in place). A card that only gained or lost links says which.
 */
export function unitStatusParts(
  unit: Pick<DiDiffUnit, 'status' | 'renamed' | 'facets' | 'dependencies'> & {rows?: readonly RegistrationRow[] | undefined},
): StatusPart[] {
  const generic = statusParts(unit)
  const modified = (label: string): StatusPart => ({status: 'modified', glyph: '~', icon: statusIcons.modified, label})
  if (unit.status === 'unchanged' && !unit.renamed) {
    return unit.dependencies.length ? [modified(dependencyWords(unit.dependencies))] : generic
  }
  const words = listingWords(unit.rows, unit.dependencies, () => facetWords(unit.facets, unit.dependencies.length > 0))
  if (!words || unit.status !== 'modified') return generic
  const parts = unit.renamed ? [...generic.filter(part => part.status === 'renamed'), modified(words)] : [modified(words)]
  return svgStatusWidth(parts, unit) <= diMetrics.width - 2 * cardTextMetrics.footerInset ? parts : generic
}
