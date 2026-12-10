// The renderer's own details of the selection (its `details` message), as a host's details show them.
import type {
  DetailsChange,
  DetailsField,
  DetailsItem,
  DetailsLine,
  DetailsPassage,
  DetailsSection,
  RendererDetails,
} from '@githubnext/projections-renderer-sdk/protocol'

/**
 * The sections of the renderer's details a host shows for the selection: the last ones it reported, while they are of
 * the selected item (their `id`), without the sections that hold nothing. `undefined` when nothing is selected, the
 * renderer hasn't described the selection (it describes another, or doesn't send details), or it has nothing of its
 * own for it: the host shows its own details then.
 */
export function selectionDetails(reported: RendererDetails | undefined, selectedId: string | null): DetailsSection[] | undefined {
  if (!reported || selectedId === null || reported.id !== selectedId) return undefined
  const sections = reported.sections.filter(section => section.items.length > 0)
  return sections.length > 0 ? sections : undefined
}

/**
 * A details section's items as hosts lay them out: each passage a paragraph, and each run of consecutive lines one
 * list, as of consecutive fields, in the section's order.
 */
export type DetailBlock =
  | {type: 'passage'; key: string; item: DetailsPassage}
  | {type: 'lines'; key: string; items: DetailsLine[]}
  | {type: 'fields'; key: string; items: DetailsField[]}

/** A section's items as blocks (`DetailBlock`), each keyed by where it starts in the section. */
export function detailBlocks(items: readonly DetailsItem[]): DetailBlock[] {
  const blocks: DetailBlock[] = []
  for (const [index, item] of items.entries()) {
    const key = String(index)
    const last = blocks.at(-1)
    if (item.type === 'passage') blocks.push({type: 'passage', key, item})
    else if (item.type === 'line' && last?.type === 'lines') last.items.push(item)
    else if (item.type === 'line') blocks.push({type: 'lines', key, items: [item]})
    else if (last?.type === 'fields') last.items.push(item)
    else blocks.push({type: 'fields', key, items: [item]})
  }
  return blocks
}

/** The sign a changed line or field shows beside it, as the renderer kit's marks show it. */
export const detailSigns: Record<DetailsChange, string> = {added: '+', removed: '−', modified: '~'}

/** What assistive technology hears for a changed line or field, before it. */
export const detailChangeLabels: Record<DetailsChange, string> = {added: 'Added', removed: 'Removed', modified: 'Changed'}
