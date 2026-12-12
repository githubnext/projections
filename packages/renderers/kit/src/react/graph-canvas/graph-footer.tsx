// The graph's footer strip: the focused item's label or caption, and the menu of shared dependencies.
import {useLayoutEffect, useRef, type RefObject} from 'react'
import type {CoverRect} from '../../fit.js'
import type {TransitionEdge, TransitionNode} from '../../graph-transition.js'
import {displayed} from './cards.js'

/** The room the drawn footer strip takes over the stage's foot (see `GraphFooter`). */
export interface StripRoom {
  /** The strip's box, CSS px from the frame's top left, as a host's `stage-cover` rectangles are. */
  rect: CoverRect
  /** How far the strip's top edge lies above the frame's bottom edge, CSS px. */
  foot: number
}

/**
 * The footer strip floats over the stage's foot, above what the host overlays there (`stage-inset-bottom`), as the
 * host's own overlays do: the stage and its dot grid run under it to the frame's bottom edge, and the drawing scrolls
 * under it. The drawing keeps clear of it as it does of them (`onRoom`, which `LaidOutGraph` adds to the host's cover).
 * It takes room when it has something to say: the focused item's label or the shared dependencies. A renderer that can
 * focus items (it passes GraphCanvas `focus`, if only as `undefined`) has the strip from the start, so focusing never
 * changes the drawing's room and its fit. Until something is focused, the strip is blank and paints nothing
 * (`data-blank`): the stage shows through it, and the pointer reaches the drawing under it. In a view where nothing can
 * be selected (`RendererEnvironment.selectable`), the strip is never drawn, in every pane alike. Whenever it isn't
 * drawn, its status stays mounted, visually hidden, so a focus is still announced.
 */
export function GraphFooter(props: {
  caption: string
  /**
   * When the strip is drawn: `reserved`, from the start, blank while there is nothing to say; `needed`, only while
   * there is something to say; `none`, never.
   */
  strip: 'reserved' | 'needed' | 'none'
  shared: readonly TransitionEdge[]
  nodeById: ReadonlyMap<string, TransitionNode>
  sharedOpen: boolean
  setSharedOpen: (open: boolean | ((open: boolean) => boolean)) => void
  onSelect: (id: string) => void
  /** Told the room the strip takes whenever it changes, and undefined while it isn't drawn. */
  onRoom: (room: StripRoom | undefined) => void
}) {
  const {caption, strip, shared, nodeById, sharedOpen, setSharedOpen, onSelect, onRoom} = props
  const drawn = strip === 'reserved' || (strip === 'needed' && (caption !== '' || shared.length > 0))
  const element = useRef<HTMLDivElement>(null)
  useStripRoom(element, drawn, onRoom)
  return (
    <div ref={element} className={drawn ? 'graph-footer' : 'sr-only'} {...(!caption && shared.length === 0 ? {'data-blank': ''} : {})}>
      <span role="status" {...(caption ? {title: caption} : {})}>
        {caption}
      </span>
      {shared.length > 0 && (
        <div className="shared-routes">
          <button type="button" aria-expanded={sharedOpen} onClick={() => setSharedOpen(open => !open)}>
            <span className="pk-label">Inspect {shared.length} shared dependencies</span>
          </button>
          {sharedOpen && (
            <ul className="shared-routes-list" aria-label="Shared dependencies">
              {shared.map(edge => (
                <li key={edge.key}>
                  <button
                    type="button"
                    onClick={() => {
                      setSharedOpen(false)
                      onSelect(edge.id)
                    }}
                  >
                    <span className="pk-label">
                      {displayed(nodeById.get(edge.fromId)!).label} → {displayed(nodeById.get(edge.toId)!).label}
                    </span>
                  </button>
                </li>
              ))}
            </ul>
          )}
        </div>
      )}
    </div>
  )
}

/**
 * Measures the room the strip (`element`) takes while it is `drawn`, on every resize of it or of the frame (which moves
 * it), and tells `onRoom`; undefined while it isn't drawn.
 */
function useStripRoom(element: RefObject<HTMLDivElement | null>, drawn: boolean, onRoom: (room: StripRoom | undefined) => void): void {
  useLayoutEffect(() => {
    const strip = element.current
    if (!drawn || !strip) {
      onRoom(undefined)
      return undefined
    }
    const frame = strip.ownerDocument.documentElement
    const view = strip.ownerDocument.defaultView
    const measure = () => {
      const box = strip.getBoundingClientRect()
      const top = Math.floor(box.top)
      onRoom({
        rect: {
          x: Math.floor(box.left + (view?.scrollX ?? 0)),
          y: top + Math.floor(view?.scrollY ?? 0),
          width: Math.ceil(box.width),
          height: Math.ceil(box.bottom) - top,
        },
        foot: Math.max(0, frame.clientHeight - top),
      })
    }
    measure()
    const observer = new ResizeObserver(measure)
    observer.observe(strip)
    observer.observe(frame)
    return () => observer.disconnect()
  }, [element, drawn, onRoom])
}
