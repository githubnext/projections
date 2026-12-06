import type {AnnotationTone} from '@githubnext/projections-renderer-sdk/protocol'
import type {Row, ViewSubject} from '../model.js'
import {targetResolver, type TargetAnnotation} from './target.js'

/**
 * Combines target annotations into one marker per presented row, and lists
 * the annotations whose targets the subject doesn't present.
 */
export function placeAnnotations(
  subject: ViewSubject,
  rows: readonly Row[],
  annotations: readonly TargetAnnotation[],
): {
  marks: {id: string; count?: number; label?: string; tone?: AnnotationTone}[]
  byRow: Map<string, TargetAnnotation[]>
  unplaced: TargetAnnotation[]
} {
  const byRow = new Map<string, TargetAnnotation[]>()
  const unplaced: TargetAnnotation[] = []
  // Rows and items are indexed once: a verification may mark thousands of items.
  const resolve = targetResolver(subject, rows)
  for (const annotation of annotations) {
    const resolution = resolve(annotation.target)
    const rowId = resolution.status === 'present' ? resolution.rowId : resolution.rowId
    if (rowId === undefined) {
      unplaced.push(annotation)
      continue
    }
    const list = byRow.get(rowId)
    if (list) list.push(annotation)
    else byRow.set(rowId, [annotation])
  }
  const marks = [...byRow].map(([id, list]) => {
    const counted = list.filter(item => item.count !== undefined)
    const count = counted.length ? counted.reduce((sum, item) => sum + item.count!, 0) : undefined
    const tone: AnnotationTone | undefined = list.some(item => item.tone === 'attention')
      ? 'attention'
      : list.every(item => item.tone === 'done')
        ? 'done'
        : list.every(item => item.tone === 'subtle')
          ? 'subtle'
          : list.some(item => item.tone)
            ? 'neutral'
            : undefined
    const label = list.length === 1 ? list[0]!.label : undefined
    return {id, ...(count === undefined ? {} : {count}), ...(label === undefined ? {} : {label}), ...(tone === undefined ? {} : {tone})}
  })
  return {marks, byRow, unplaced}
}

type Mark = ReturnType<typeof placeAnnotations>['marks'][number]

/**
 * The embedder's markers with the host's own (a verification's), one per row: a row both mark keeps both counts and
 * both labels, and the more urgent tone (`attention` over the others).
 */
export function mergeMarks(embedder: readonly Mark[], host: readonly Mark[]): Mark[] {
  if (!host.length) return [...embedder]
  const own = new Map(host.map(mark => [mark.id, mark]))
  const merged = embedder.map((mark): Mark => {
    const other = own.get(mark.id)
    if (!other) return mark
    own.delete(mark.id)
    const count = mark.count === undefined && other.count === undefined ? undefined : (mark.count ?? 0) + (other.count ?? 0)
    const labels = [mark.label, other.label].filter(label => label !== undefined)
    const tone = mark.tone === 'attention' || other.tone === 'attention' ? 'attention' : (mark.tone ?? other.tone)
    return {
      id: mark.id,
      ...(count === undefined ? {} : {count}),
      ...(labels.length ? {label: labels.join(', ')} : {}),
      ...(tone === undefined ? {} : {tone}),
    }
  })
  return [...merged, ...own.values()]
}
