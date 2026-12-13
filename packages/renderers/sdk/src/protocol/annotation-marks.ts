// The markers a host's `annotations` message asks a renderer to draw.
import {rendererLimits} from './frame.js'
import {
  annotationShapes,
  annotationTones,
  type AnnotationMark,
  type AnnotationShape,
  type AnnotationTone,
  type HostMessage,
} from './messages.js'
import {keys, record, text} from './validation.js'

type Fields = Record<string, unknown>

/** Whether a value is one of `annotationShapes`. */
const isAnnotationShape = (value: unknown): value is AnnotationShape => annotationShapes.some(shape => shape === value)

/** Validates one annotation mark: an item's ID, and an optional count, label, tone and shape within their limits. */
function annotationMark(item: unknown): AnnotationMark | undefined {
  if (!record(item) || !keys(item, ['id', 'count', 'label', 'tone', 'shape']) || !text(item.id) || !item.id) return undefined
  const {count, label, tone, shape} = item
  if (
    count !== undefined &&
    !(Number.isSafeInteger(count) && (count as number) >= 0 && (count as number) <= rendererLimits.annotationCount)
  ) {
    return undefined
  }
  if (label !== undefined && !(typeof label === 'string' && label.length <= rendererLimits.annotationLabel)) return undefined
  if (tone !== undefined && !annotationTones.includes(tone as AnnotationTone)) return undefined
  if (shape !== undefined && !isAnnotationShape(shape)) return undefined
  return {
    id: item.id,
    ...(count === undefined ? {} : {count: count as number}),
    ...(label === undefined ? {} : {label}),
    ...(tone === undefined ? {} : {tone: tone as AnnotationTone}),
    ...(isAnnotationShape(shape) ? {shape} : {}),
  }
}

/** Validates an `annotations` message's marks. */
export function parseAnnotations(message: Fields): HostMessage | undefined {
  const {items} = message
  if (!Array.isArray(items) || items.length > rendererLimits.annotations) return undefined
  const parsed: AnnotationMark[] = []
  for (const item of items) {
    const mark = annotationMark(item)
    if (!mark) return undefined
    parsed.push(mark)
  }
  return {type: 'annotations', items: parsed}
}
