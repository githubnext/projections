// Marks a layer's pieces filtered while the item each is drawn for is: the SDK marks only entity elements.
import {useLayoutEffect, type RefObject} from 'react'
import {filteredAttribute} from '@githubnext/projections-renderer-sdk/interactions'

/**
 * Each piece of `layer` (matching `pieces`) drawn apart from its item, such as an edge label's pill or a boundary's
 * heading over the relationships, recedes with that item: the host's filter and find mark the item
 * (`data-projections-filtered`, which the SDK sets on entity elements), and the piece, which isn't one, takes the same
 * mark, kept in step as the marks change. `ownerOf` finds a piece's item in the drawing.
 */
export function useFilteredWith(
  layer: RefObject<SVGGElement | null>,
  pieces: string,
  ownerOf: (piece: Element, svg: SVGSVGElement) => Element | null,
): void {
  useLayoutEffect(() => {
    const element = layer.current
    const svg = element?.ownerSVGElement
    if (!element || !svg) return undefined
    const sync = () => {
      for (const piece of element.querySelectorAll(pieces)) {
        const filtered = ownerOf(piece, svg)?.hasAttribute(filteredAttribute) ?? false
        if (filtered !== piece.hasAttribute(filteredAttribute)) piece.toggleAttribute(filteredAttribute, filtered)
      }
    }
    sync()
    const observer = new MutationObserver(sync)
    observer.observe(svg, {subtree: true, attributes: true, attributeFilter: [filteredAttribute]})
    return () => observer.disconnect()
  })
}
