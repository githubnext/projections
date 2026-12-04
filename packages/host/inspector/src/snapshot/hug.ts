// The height a hugging card's stage asks for when it holds two panes (side by side or swipe).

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
