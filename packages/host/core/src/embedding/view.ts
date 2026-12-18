// What the embedding bridge tells the embedder about the view, and the markers it draws for it: pure functions of the
// view's controller and the embedder's anchors.
import type {ProjectionController} from '../projection.js'
import type {ProjectionSelection, ProjectionTarget, TargetAnnotation} from '../targets/target.js'
import {decodeAnchor, encodeAnchor} from './anchor.js'
import {anchorMaxLength, selectionAnchorsMax, selectionLabelMaxLength} from './constants.js'
import {annotationStateTones, type AnchorStatus, type ArtifactMessage, type EmbeddingAnnotation, type EmbeddingRect} from './protocol.js'

/** The target a selection is anchored at: the one chosen, else its `after` item (where review comments go), else any. */
function selectedTarget(selection: ProjectionSelection): ProjectionTarget | undefined {
  return selection.target ?? selection.targets.find(target => target.side === 'after') ?? selection.targets[0]
}

/** `text` cut to `max` characters, ending with an ellipsis when it was longer. */
function cut(text: string, max: number): string {
  return text.length <= max ? text : `${text.slice(0, max - 1)}…`
}

/** A rectangle in whole CSS px, or `null` for one that isn't finite. */
function wholeRect(rect: EmbeddingRect): EmbeddingRect | null {
  const whole = {x: Math.round(rect.x), y: Math.round(rect.y), width: Math.round(rect.width), height: Math.round(rect.height)}
  return Object.values(whole).every(Number.isFinite) ? whole : null
}

/** `target`'s anchor, or `null` when it would be longer than the bridge accepts back (`anchorMaxLength`). */
export function outboundAnchor(projection: string, target: ProjectionTarget): string | null {
  const anchor = encodeAnchor(projection, target)
  return anchor.length <= anchorMaxLength ? anchor : null
}

const noSelection: Extract<ArtifactMessage, {type: 'selection'}> = {type: 'selection', anchor: null, anchors: [], label: null, rect: null}

/**
 * What the embedder is told of the selection: its anchor (the target chosen, or the row's `after` item), every item the
 * row stands for, its label as plain text, and where it is drawn in the artifact's viewport (`null` when out of view).
 * An item whose anchor would be too long to send back has none (`outboundAnchor`).
 */
export function selectionMessage(
  controller: ProjectionController | null,
  projection: string | undefined,
): Extract<ArtifactMessage, {type: 'selection'}> {
  const selection = controller?.selection
  const target = selection && selectedTarget(selection)
  if (!controller || !selection || !target || projection === undefined) return noSelection
  const drawn = controller.anchorFor()
  return {
    type: 'selection',
    anchor: outboundAnchor(projection, target),
    anchors: selection.targets.flatMap(item => outboundAnchor(projection, item) ?? []).slice(0, selectionAnchorsMax),
    label: controller.selectedRow ? cut(controller.selectedRow.label, selectionLabelMaxLength) : null,
    rect: drawn ? wholeRect(drawn) : null,
  }
}

/** The view's markers for the embedder's annotations: those on this projection, with a tone for their state. */
export function placedAnnotations(items: readonly EmbeddingAnnotation[], projection: string | undefined): TargetAnnotation[] {
  if (projection === undefined) return []
  return items.flatMap(item => {
    const decoded = decodeAnchor(item.anchor)
    if (decoded?.projection !== projection) return []
    return [
      {
        target: decoded.target,
        ...(item.count === undefined ? {} : {count: item.count}),
        ...(item.label === undefined ? {} : {label: item.label}),
        ...(item.state === undefined ? {} : {tone: annotationStateTones[item.state]}),
      },
    ]
  })
}

/** Where an anchor's item is in the view, without its digest. */
export function anchorStatus(anchor: string, controller: ProjectionController, projection: string | undefined): AnchorStatus {
  const decoded = decodeAnchor(anchor)
  if (!decoded) return {anchor, present: false, reason: 'invalid'}
  if (decoded.projection !== projection) return {anchor, present: false, reason: 'projection'}
  const resolution = controller.resolveTarget(decoded.target)
  return resolution.status === 'present' ? {anchor, present: true} : {anchor, present: false, reason: resolution.reason}
}

/** `statuses` with the present anchors' digests (`EmbeddingView.digests`); a failure leaves them out. */
export async function withDigests(
  statuses: AnchorStatus[],
  digests: ((targets: readonly ProjectionTarget[]) => Promise<readonly (string | undefined)[]>) | undefined,
): Promise<AnchorStatus[]> {
  const present = statuses.flatMap(status => {
    const target = status.present ? decodeAnchor(status.anchor)?.target : undefined
    return target ? [{status, target}] : []
  })
  if (!digests || present.length === 0) return statuses
  try {
    const found = await digests(present.map(item => item.target))
    present.forEach((item, index) => {
      const digest = found[index]
      if (digest) item.status.digest = digest
    })
  } catch {
    // A digest is a convenience; the statuses stand without it.
  }
  return statuses
}
