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
