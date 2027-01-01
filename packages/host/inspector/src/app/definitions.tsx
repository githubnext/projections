import type {ReactNode} from 'react'
import {type DefaultComparatorOptions, type Definition, customComparator, customRendererPath} from '@githubnext/projections-schemas'
import type {PartOverrides} from '../parts/model.js'
import type {InspectorDefinitionList, InspectorPolicy} from '../types.js'
import {keyed} from '@githubnext/projections-renderer-sdk/presentation'

/**
 * What the runner reports of a projection defined at a revision: its scenarios and its custom renderer's dev server or
 * why it is unavailable. A runner that reports no policy for it reports none of these.
 */
export function definitionPolicy(list: Pick<InspectorDefinitionList, 'policies'> | undefined, id: string): InspectorPolicy {
  return list?.policies?.find(policy => policy.id === id) ?? {id}
}

/** The repository file a definition's part comes from, when it names one: the extractor's script, the renderer bundle, the comparator file. */
export function partPath(definition: Definition | undefined, part: 'extractor' | 'renderer' | 'comparator'): string | undefined {
  if (!definition) return undefined
  if (part === 'extractor') {
    const extractor = definition.extractor
    if (typeof extractor === 'string') return undefined
    if ('script' in extractor) return extractor.script
    return extractor.sources?.[0] ?? extractor.command.slice(1).find(arg => /\.[a-z0-9]+$/iu.test(arg) && !arg.startsWith('-'))
  }
  if (part === 'renderer') return typeof definition.renderer === 'string' ? undefined : customRendererPath(definition.renderer)
  return customComparator(definition.comparator)?.file
}

/** The order a definition's default comparator options set: none for a comparator file or a built-in comparator. */
export function defaultComparatorOrder(comparator: Definition['comparator']): DefaultComparatorOptions['order'] {
  if (typeof comparator !== 'object' || 'file' in comparator || 'builtin' in comparator) return undefined
  return comparator.options?.order
}

/**
 * Why the pair was replayed, from the runner's change kinds (`GET /api/changes`) for one projection, with the
 * file it names in mono where the definition says which file that is. `undefined` when nothing of this projection changed.
 */
export function changeReason(
  change: {kinds: readonly string[]; complete: boolean},
  id: string,
  definition: Definition | undefined,
  scenarios: string | undefined,
): {node: ReactNode; plain: string} | undefined {
  if (!change.complete) return {node: 'after files changed', plain: 'after files changed'}
  const parts: {node: ReactNode; plain: string}[] = []
  const named = (path: string | undefined, fallback: string) =>
    path ? {node: <code className="pj:font-mono">{path}</code>, plain: path} : {node: fallback, plain: fallback}
  for (const kind of change.kinds) {
    if (kind === 'definitions') parts.push(named(undefined, 'the definition'))
    else if (kind === 'working-tree') parts.push(named(undefined, 'the working tree'))
    else if (kind === `extractor:${id}`) parts.push(named(partPath(definition, 'extractor'), 'the extractor'))
    else if (kind === `renderer:${id}`) parts.push(named(partPath(definition, 'renderer'), 'the renderer'))
    else if (kind === `comparator:${id}`) parts.push(named(partPath(definition, 'comparator'), 'the comparator'))
    else if (kind === `scenarios:${id}`) parts.push(named(scenarios, 'the scenarios'))
  }
  if (!parts.length) return undefined
  return {
    node: (
      <>
        after{' '}
        {keyed(parts, part => part.plain).map(([key, part], index) => (
          <span key={key}>
            {index ? ', ' : ''}
            {part.node}
          </span>
        ))}{' '}
        changed
      </>
    ),
    plain: `after ${parts.map(part => part.plain).join(', ')} changed`,
  }
}

/**
 * A repository's identity for remembering things per repository in this browser. The Inspector API names no
 * repository, so it is the set of projections the working tree defines.
 */
export function repositoryKey(list: Pick<InspectorDefinitionList, 'definitions'>): string {
  return list.definitions
    .map(definition => definition.id)
    .toSorted()
    .join(',')
}

/**
 * Whose parts a projection uses with the session's part overrides: whose extractor runs and whether its own custom
 * renderer is shown, with their policies, and whether the runner extracts at all (`executionAuthorized`: false for a
 * saved document or renderer scenarios).
 */
export function projectionParts(definitions: InspectorDefinitionList | undefined, projection: string, override: PartOverrides | undefined) {
  const policy = definitionPolicy(definitions, projection)
  // The projection whose extractor runs, and whose custom renderer is shown: the definition's own, or an override's.
  const extractorFrom = override?.extractor?.startsWith('projection:') ? override.extractor.slice('projection:'.length) : projection
  const rendererFrom = override?.renderer?.startsWith('custom:') ? override.renderer.slice('custom:'.length) : projection
  const rendererPolicy = definitionPolicy(definitions, rendererFrom)
  const usesOwnRenderer = !override?.renderer || override.renderer.startsWith('custom:')
  const authorized = Boolean(definitions?.executionAuthorized)
  return {policy, extractorFrom, rendererPolicy, usesOwnRenderer, authorized}
}
