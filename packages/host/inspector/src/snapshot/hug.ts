// The height a hugging card's stage asks for when it holds two panes (side by side or swipe), and the width the
// renderers' content asks for.

import {rendererLimits} from '@githubnext/projections-renderer-sdk/protocol'

/**
 * The stage height that gives each of two panes the height its renderer asks for: the stage's `current` height (its
 * labels, gaps and padding included) plus what the panes still lack, from each pane's `requested` height and its
 * frame's `actual` one. Left and right panes and swipe's layers share one height, so they grow by the larger shortfall;
 * stacked panes split the stage into two equal rows, so each row grows by it. A shortfall below zero hugs the content
 * closer. Undefined until both panes have asked.
 */
export function pairedHeight({
  current,
  requested,
  actual,
  stacked,
}: {
  current: number
  requested: readonly [number | undefined, number | undefined]
  actual: readonly [number, number]
  stacked: boolean
}): number | undefined {
  const [before, after] = requested
  if (before === undefined || after === undefined) return undefined
  const short = Math.max(before - actual[0], after - actual[1])
  return Math.max(0, Math.round(current + (stacked ? 2 * short : short)))
}

/** One pane as `requestedWidth` reads it: its content's shape and asked-for height, and its frame's width. */
export interface PaneWidth {
  /** The shape (width / height) of the content the renderer fits to its stage, as it reports it. */
  aspect: number | undefined
  /** The height, CSS px, the renderer asks its frame for. */
  requested: number | undefined
  /** The frame's width, CSS px. */
  actual: number
}

/**
 * The page width at which every pane's frame is as wide as its renderer's content where it opens: the page's
 * `current` width plus what the widest-lacking pane still lacks, twice over when the panes sit left and right
 * (`columns`), as each column gets half of what the page grows by. A renderer that fits its content to its frame's
 * width asks for the height the content takes there, and opens at its smallest readable text when fitting would draw
 * it smaller; so the content is as wide as its aspect times that height, wider than its frame when the frame cuts it
 * off. Heights and aspects are taken within `rendererLimits`, as the host takes them. Undefined while a pane hasn't
 * reported both.
 */
export function requestedWidth({
  current,
  panes,
  columns,
}: {
  current: number
  panes: readonly PaneWidth[]
  columns: boolean
}): number | undefined {
  if (!panes.length) return undefined
  let short = -Infinity
  for (const {aspect, requested, actual} of panes) {
    if (aspect === undefined || requested === undefined || !(aspect > 0) || !(requested > 0)) return undefined
    const shape = Math.min(rendererLimits.aspect.max, Math.max(rendererLimits.aspect.min, aspect))
    const height = Math.min(rendererLimits.maxHeight, Math.max(rendererLimits.minHeight, requested))
    short = Math.max(short, shape * height - actual)
  }
  return Math.max(0, Math.round(current + (columns ? 2 : 1) * short))
}

/** One pane as `naturalWidth` reads it: the frame width its renderer's content takes at its own size, and its frame's. */
export interface PaneNaturalWidth {
  /** The frame width, CSS px, the renderer reports its content takes whole at its own size (its `width`). */
  natural: number | undefined
  /** The frame's width, CSS px. */
  actual: number
}

/**
 * The page width at which every pane's frame is as wide as its renderer's content at its own size: the page's
 * `current` width plus what the pane lacking most still lacks (less what it has to spare), twice over when the panes
 * sit left and right (`columns`). A hugging image is as wide as this. Undefined unless every pane reports its width: a
 * renderer whose content fills whatever width it is given has no width of its own.
 */
export function naturalWidth({
  current,
  panes,
  columns,
}: {
  current: number
  panes: readonly PaneNaturalWidth[]
  columns: boolean
}): number | undefined {
  if (!panes.length) return undefined
  let lack = -Infinity
  for (const {natural, actual} of panes) {
    if (natural === undefined || !(natural > 0)) return undefined
    lack = Math.max(lack, Math.min(rendererLimits.maxWidth, natural) - actual)
  }
  return Math.max(1, Math.ceil(current + (columns ? 2 : 1) * lack))
}
