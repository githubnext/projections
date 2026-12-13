import type {AnnotationMark} from '@githubnext/projections-renderer-sdk/protocol'
import {cn} from './lib/utils.js'

/**
 * Marker tones never use change colors, so they don't read as added, removed or modified. Open threads
 * (`attention`) take the lens, the theme's only accent; the others stay neutral.
 */
const tones: Record<string, string> = {
  neutral: 'pj:border-border pj:bg-muted pj:text-muted-foreground pj:hover:bg-accent',
  attention: 'pj:border-transparent pj:bg-lens pj:text-lens-foreground pj:hover:bg-lens/90',
  done: 'pj:border-transparent pj:bg-muted pj:text-muted-foreground pj:hover:bg-accent',
  subtle: 'pj:border-dashed pj:border-input pj:bg-background pj:text-muted-foreground pj:hover:bg-muted',
}

/** The accessible name of a row's annotation marker. */
export function annotationName(mark: Pick<AnnotationMark, 'count' | 'label'>, rowLabel: string): string {
  return `${mark.label ?? (mark.count !== undefined && mark.count !== 0 ? `${mark.count} ${mark.count === 1 ? 'annotation' : 'annotations'}` : 'Annotation')} on ${rowLabel}`
}

/** A diamond marker's turned square, by tone: the same fills and edges as a round marker's, on the square, not the button. */
const diamondSurfaces: Record<string, string> = {
  neutral: 'pj:border-border pj:bg-muted',
  attention: 'pj:border-transparent pj:bg-lens',
  done: 'pj:border-transparent pj:bg-muted',
  subtle: 'pj:border-dashed pj:border-input pj:bg-background',
}

/** A diamond marker's count, by tone, on its turned square. */
const diamondInks: Record<string, string> = {
  neutral: 'pj:text-muted-foreground',
  attention: 'pj:text-lens-foreground',
  done: 'pj:text-muted-foreground',
  subtle: 'pj:text-muted-foreground',
}

const markerBase =
  'ph-annotation pj:inline-flex pj:shrink-0 pj:items-center pj:justify-center pj:align-middle pj:text-[11px] pj:font-semibold pj:leading-none pj:tabular-nums pj:transition-colors pj:focus-visible:outline-hidden pj:focus-visible:ring-1 pj:focus-visible:ring-ring'

/**
 * How a marker is drawn by its shape: a pill for `round` (the default), or for `diamond` (a structural rule violation)
 * a square box, at least 28px and growing with its count, holding a square turned 45° 4px inside it, as the renderer's
 * badges draw it.
 */
function markerParts(mark: AnnotationMark): {button: string; square?: string} {
  const tone = mark.tone ?? 'neutral'
  if (mark.shape !== 'diamond') {
    return {button: cn(markerBase, 'pj:h-5 pj:min-w-5 pj:rounded-full pj:border pj:px-1.5', tones[tone])}
  }
  return {
    button: cn(markerBase, 'pj:relative pj:isolate pj:aspect-square pj:min-w-7 pj:px-[5px] pj:hover:brightness-110', diamondInks[tone]),
    square: cn('pj:absolute pj:inset-1 pj:-z-1 pj:rotate-45 pj:rounded-[3px] pj:border', diamondSurfaces[tone]),
  }
}

/**
 * A small badge showing that an embedder annotated a presented row (for example with comments), or that it breaks a
 * structural rule (a diamond): the count, or a dot. Activating it reports the activation to the embedder; the host
 * draws no annotation content itself.
 */
export function AnnotationMarker({
  mark,
  rowLabel,
  onActivate,
  className,
}: {
  mark: AnnotationMark
  rowLabel: string
  onActivate: (rowId: string) => void
  className?: string
}) {
  const parts = markerParts(mark)
  return (
    <button
      type="button"
      className={cn(parts.button, className)}
      data-annotation-id={mark.id}
      data-tone={mark.tone ?? 'neutral'}
      data-shape={mark.shape ?? 'round'}
      aria-label={annotationName(mark, rowLabel)}
      title={annotationName(mark, rowLabel)}
      onClick={event => {
        event.stopPropagation()
        onActivate(mark.id)
      }}
    >
      {parts.square && <span aria-hidden="true" className={parts.square} />}
      {mark.count !== undefined && mark.count !== 0 ? (
        mark.count
      ) : (
        <span aria-hidden="true" className="pj:h-1.5 pj:w-1.5 pj:rounded-full pj:bg-current" />
      )}
    </button>
  )
}
