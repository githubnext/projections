// Where every item is drawn in each animation frame, from when a recording starts until it is read (for the probe's
// `motionStart` and `motionRead`): what the `scope-switch` check reads a view change from.
import type {MotionFrame} from '../types.js'
import {motionBand, motionFadingOpacity, motionStillFrames} from '../constants.js'
import {ownViewChangeAttribute} from '@githubnext/projections-renderer-sdk/presentation'
import {effectiveOpacity, type OpacityCache} from './opacity.js'
import {shownRoutes} from './routes.js'

declare global {
  /** The recording under way in this renderer document, if one is. */
  var projectionsMotion: {frames: MotionFrame[]; start: number; stop: () => void; drawn: (ms: number) => MotionFrame} | undefined
}

/**
 * Which of an item's drawings an element is, where the renderer names them: a relationship drawn as several links
 * (`data-link-key`, `data-edge-key`) or raised over its cards (`data-raised-link`). Their order in the document can
 * change from frame to frame, so they are told apart by name; what isn't named is told apart by its order.
 */
function drawnAs(element: Element, id: string): string {
  const raised = element.getAttribute('data-raised-link')
  if (raised !== null) return ` raised ${raised}`
  const link = element.getAttribute('data-link-key') ?? element.getAttribute('data-edge-key')
  return link === null || link === id ? '' : ` ${link}`
}

/**
 * Every item drawn and visible (`data-entity-id`, each of its named drawings apart, see `drawnAs`, and the second of a
 * repeated one keyed `id#1`, and so on) within
 * `motionBand` viewports of the view, by its box on screen, CSS px: `[x, y, width, height]`; the keys of those drawn
 * part-transparent, fading in or out (`motionFadingOpacity`); the keys of those inside a picture that moves itself
 * (`ownViewChangeAttribute`); and the labels drawn and visible (`drawnLabels`).
 */
function drawnItems(
  named: Map<Element, string>,
): Pick<MotionFrame, 'items' | 'fading' | 'own' | 'drawings' | 'unnamed' | 'labels' | 'fadingLabels'> {
  const items: Record<string, [number, number, number, number]> = {}
  const naming = new Map<Element, string>()
  const fading: string[] = []
  const own: string[] = []
  const drawings: Record<string, string> = {}
  const seen = new Map<string, number>()
  const cache: OpacityCache = new Map()
  const [top, bottom] = [-innerHeight * motionBand, innerHeight * (1 + motionBand)]
  for (const element of document.querySelectorAll('[data-entity-id]')) {
    const entity = element.getAttribute('data-entity-id') ?? ''
    const id = `${entity}${drawnAs(element, entity)}`
    const repeat = seen.get(id) ?? 0
    seen.set(id, repeat + 1)
    const {x, y, width, height} = element.getBoundingClientRect()
    if ((!width && !height) || y + height < top || y > bottom) continue
    // What no one sees (hidden, or wholly transparent until it fades in) isn't drawn anywhere yet.
    if (!element.checkVisibility({visibilityProperty: true, opacityProperty: true})) continue
    const key = repeat ? `${id}#${repeat}` : id
    items[key] = [x, y, width, height]
    naming.set(element, key)
    if (id !== entity) drawings[key] = entity
    if (effectiveOpacity(element, cache) < motionFadingOpacity) fading.push(key)
    if (element.closest(`[${ownViewChangeAttribute}]`)) own.push(key)
  }
  const unnamed = stillDrawn(named, naming)
  named.clear()
  for (const [element, key] of naming) named.set(element, key)
  const labels = drawnLabels(cache)
  return {
    items,
    ...(fading.length ? {fading} : {}),
    ...(own.length ? {own} : {}),
    ...(Object.keys(drawings).length ? {drawings} : {}),
    ...(unnamed.length ? {unnamed} : {}),
    ...labels,
  }
}

/**
 * The keys of the items the frame before drew (`named`, each element by its key) whose element is still drawn and
 * visible now but names no item (`naming` hasn't it): its `data-entity-id` taken off while it stays where it was.
 */
function stillDrawn(named: ReadonlyMap<Element, string>, naming: ReadonlyMap<Element, string>): string[] {
  const kept: string[] = []
  for (const [element, key] of named) {
    if (naming.has(element) || !element.isConnected) continue
    const {width, height} = element.getBoundingClientRect()
    if ((width || height) && element.checkVisibility({visibilityProperty: true, opacityProperty: true})) kept.push(key)
  }
  return kept
}

/**
 * The labels drawn and visible (`data-projections-label`), each by its key, as its box on screen, CSS px, wherever it is
 * (a label carried out of the view and back is drawn throughout, not hidden and shown again); and the keys of those drawn
 * part-transparent (`motionFadingOpacity`), fading out or in with their relationships.
 */
function drawnLabels(cache: OpacityCache): Pick<MotionFrame, 'labels' | 'fadingLabels'> {
  const labels: Record<string, [number, number, number, number]> = {}
  const fading: string[] = []
  for (const element of document.querySelectorAll('[data-projections-label]')) {
    const {x, y, width, height} = element.getBoundingClientRect()
    if ((!width && !height) || !element.checkVisibility({visibilityProperty: true, opacityProperty: true})) continue
    const key = element.getAttribute('data-projections-label') ?? ''
    labels[key] = [x, y, width, height]
    if (effectiveOpacity(element, cache) < motionFadingOpacity) fading.push(key)
  }
  return {...(Object.keys(labels).length ? {labels} : {}), ...(fading.length ? {fadingLabels: fading} : {})}
}

/** Each routed link drawn now, by its key, as its path data (see `shownRoutes`). */
const drawnRoutes = (): Record<string, string> => Object.fromEntries(shownRoutes().map(({key, d}) => [key, d]))

/**
 * Starts recording where every item is drawn in each animation frame, from this one on, ending any recording before;
 * with `routes`, each routed link's path data too (`MotionFrame.routes`).
 */
export function motionStart({routes = false}: {routes?: boolean} = {}): void {
  globalThis.projectionsMotion?.stop()
  const frames: MotionFrame[] = []
  const start = performance.now()
  let handle = 0
  // Each element drawn in the last frame, by the item it drew, to tell one still drawn unnamed from one gone.
  const named = new Map<Element, string>()
  const drawn = (ms: number): MotionFrame => (routes ? {ms, ...drawnItems(named), routes: drawnRoutes()} : {ms, ...drawnItems(named)})
  const record = (now: number) => {
    frames.push(drawn(now - start))
    handle = requestAnimationFrame(record)
  }
  frames.push(drawn(0))
  handle = requestAnimationFrame(record)
  globalThis.projectionsMotion = {frames, start, stop: () => cancelAnimationFrame(handle), drawn}
}

/** Ends the recording and returns its frames, the last drawn now; none when no recording was started. */
export function motionRead(): {frames: MotionFrame[]; viewport: {width: number; height: number}} {
  const recording = globalThis.projectionsMotion
  globalThis.projectionsMotion = undefined
  recording?.stop()
  const frames = recording?.frames ?? []
  // Drawn now, however long after the last frame: a layout that held up the frames shows as the wait it was.
  if (recording) frames.push(recording.drawn(performance.now() - recording.start))
  return {frames, viewport: {width: innerWidth, height: innerHeight}}
}

/** Resolves after `count` animation frames. */
function afterFrames(count: number): Promise<void> {
  return new Promise(resolve => {
    const step = (left: number) => {
      if (left <= 0) resolve()
      else requestAnimationFrame(() => step(left - 1))
    }
    step(count)
  })
}

/** Resolves after two animation frames: an update the renderer was just sent is drawn by then. */
export function motionFrames(): Promise<void> {
  return afterFrames(2)
}

/**
 * Whether the view has come to rest: once `motionStillFrames` more frames are recorded, every item (and every route,
 * where the recording reads them) is drawn in the same place in each of them. False without a recording.
 */
export async function motionStill(): Promise<boolean> {
  const recording = globalThis.projectionsMotion
  if (!recording) return false
  await afterFrames(motionStillFrames)
  const last = recording.frames.slice(-motionStillFrames)
  // Its routes too, where it records them: a route can still be moving into place round cards at rest.
  const drawn = (frame: MotionFrame | undefined) => JSON.stringify([frame?.items, frame?.routes])
  const first = drawn(last[0])
  return last.length === motionStillFrames && last.every(frame => drawn(frame) === first)
}
