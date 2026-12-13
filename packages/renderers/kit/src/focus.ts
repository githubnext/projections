// Where a kit renderer's opening view looks: the host's focus request, or a comparison's changes while the host shows
// changes only.
import type {FilterPayload, InitPayload, RendererFocus} from '@githubnext/projections-renderer-sdk/protocol'
import {isChanged} from './emphasis.js'
import type {ComparisonModel} from './model.js'

/** Marks a scroll container whose renderer places its own opening view (see `useScrollAnchor`): the shell leaves it. */
export const placedAttribute = 'data-projections-placed'

const changesFocus: RendererFocus = {on: 'changes'}

/** The host's focus request, else the comparison's changes while it shows changes only. */
export function focusRequest(init: InitPayload | undefined, filter: FilterPayload | undefined): RendererFocus | undefined {
  if (init?.focus) return init.focus
  return init?.mode === 'comparison' && filter?.changesOnly ? changesFocus : undefined
}

/**
 * The selection IDs a focus request names, in a model: its item, or every changed entity and relationship. Undefined
 * when it names none (`all`, or no request); in diff mode without a request, the changes.
 */
export function focusedIds(model: ComparisonModel | undefined, focus: RendererFocus | undefined, diff: boolean): Set<string> | undefined {
  if (focus?.id !== undefined) return new Set([focus.id])
  if (model?.mode !== 'comparison' || focus?.on === 'all' || (!focus && !diff)) return undefined
  return new Set([...model.entities, ...model.relationships].filter(isChanged).map(row => row.id))
}

/**
 * Whether the picture opens on the item a focus request names, as the renderer tells its host (`DrawnSize.focused`): its
 * ID names one of the model's entities or relationships, or an item a row contains (`containers`, from
 * `focusContainers`), which the opening view opens on instead, that the picture draws: in the Changes scope, one it
 * shows (`shown`, `ScopeView.shown`), so an item outside it isn't taken for one opened on. Undefined without an item,
 * or before the model.
 */
export function focusFound(
  model: Pick<ComparisonModel, 'entities' | 'relationships'> | undefined,
  focus: RendererFocus | undefined,
  containers: readonly string[] | undefined,
  shown?: ReadonlySet<string>,
): boolean | undefined {
  const id = focus?.id
  if (id === undefined || !model) return undefined
  const drawn = (row: string) => !shown || shown.has(row)
  return [...model.entities, ...model.relationships].some(row => row.id === id && drawn(id)) || Boolean(containers?.some(drawn))
}

/**
 * The rows that contain `id` in a model (its `contains` parents in either revision, then theirs), nearest first, each
 * once. A focus request can name an item the picture doesn't draw on its own, such as a step counted in its test's row:
 * the opening view then looks for these in turn, so it opens on the nearest drawn item that holds it (`useOpeningReveal`).
 */
export function focusContainers(model: Pick<ComparisonModel, 'relationships' | 'entityRow'>, id: string): string[] {
  const parents = new Map<string, string[]>()
  for (const change of model.relationships) {
    for (const side of ['before', 'after'] as const) {
      const relationship = change[side]
      if (relationship?.kind !== 'contains') continue
      const from = model.entityRow[side].get(relationship.from),
        to = model.entityRow[side].get(relationship.to)
      if (from === undefined || to === undefined || from === to) continue
      const known = parents.get(to) ?? []
      if (!known.includes(from)) parents.set(to, [...known, from])
    }
  }
  const found: string[] = []
  const seen = new Set([id])
  // Breadth first, so a nearer container comes before a farther one.
  for (let level = [id]; level.length;) {
    const next: string[] = []
    for (const child of level) {
      for (const parent of parents.get(child) ?? []) {
        if (seen.has(parent)) continue
        seen.add(parent)
        found.push(parent)
        next.push(parent)
      }
    }
    level = next
  }
  return found
}
