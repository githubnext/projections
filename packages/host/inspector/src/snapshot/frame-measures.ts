// What a snapshot's hugging card measures as the page lays it out: the height its panes ask for, the page widths its
// renderers' content asks for and takes at its own size, and the page width its summary bar takes on one line.

import {useLayoutEffect, useState} from 'react'
import {keptPaneSelector, twoPaneMode, type ProjectionController} from '@githubnext/projections-host'
import {summaryBarLeast, summaryBarWidth} from '@githubnext/projections-host/ui'
import {naturalWidth, pairedHeight, requestedWidth} from './hug.js'

/** The stage's shown frame hosts: not the before pane it keeps, hidden, while one frame shows. */
const shownFrameHosts = (box: HTMLElement) =>
  [...box.querySelectorAll<HTMLElement>('.ph-frame-host')].filter(frame => !frame.closest(keptPaneSelector))

/**
 * The height a stage of two panes asks for (`pairedHeight`), measured from the page as it lays out: its own box and its
 * panes' frames, again whenever either resizes. Undefined unless `enabled`.
 */
export function usePairedHeight(
  stage: {current: HTMLDivElement | null},
  projection: ProjectionController,
  enabled: boolean,
): number | undefined {
  const [height, setHeight] = useState<number>()
  const before = projection.panes.before.height,
    after = projection.panes.after.height
  useLayoutEffect(() => {
    const box = stage.current
    if (!enabled || !box) return undefined
    const measure = () => {
      const [first, second, ...more] = shownFrameHosts(box).map(frame => frame.getBoundingClientRect().height)
      const next =
        first !== undefined && second !== undefined && !more.length
          ? pairedHeight({
              current: box.getBoundingClientRect().height,
              requested: [before, after],
              actual: [first, second],
              stacked: Boolean(box.querySelector('.ph-stage-body[data-stacked]')),
            })
          : undefined
      // A pixel's difference is layout rounding, not a new height; keeping the old one ends the measuring.
      setHeight(previous => (previous !== undefined && next !== undefined && Math.abs(previous - next) < 1 ? previous : next))
    }
    // An observer reports each box once as it starts observing it, so this measures at once too.
    const observer = new ResizeObserver(measure)
    observer.observe(box)
    for (const frame of box.querySelectorAll('.ph-frame-host')) observer.observe(frame)
    return () => observer.disconnect()
  }, [stage, enabled, before, after, projection.mode])
  return enabled ? height : undefined
}

/**
 * The page width a hugging card's renderers ask for (`requestedWidth`), measured from the page as it lays out: the
 * window's width and the panes' frames, again whenever the stage or a frame resizes. Undefined unless `enabled`.
 */
export function useRequestedWidth(
  stage: {current: HTMLDivElement | null},
  projection: ProjectionController,
  enabled: boolean,
  comparing: boolean,
): number | undefined {
  const [width, setWidth] = useState<number>()
  const keys = comparing && twoPaneMode(projection.mode) ? (['before', 'after'] as const) : (['main'] as const)
  const reports = keys.map(key => [projection.panes[key].aspect, projection.panes[key].height] as const)
  const signature = JSON.stringify(reports)
  useLayoutEffect(() => {
    const box = stage.current
    if (!enabled || !box) return undefined
    const measure = () => {
      const frames = shownFrameHosts(box).map(frame => frame.getBoundingClientRect())
      const [first, second] = frames
      const next =
        frames.length === reports.length
          ? requestedWidth({
              current: document.documentElement.clientWidth,
              panes: frames.map((frame, index) => ({aspect: reports[index]?.[0], requested: reports[index]?.[1], actual: frame.width})),
              // Panes side by side start at different left edges; stacked panes and swipe's layers share one.
              columns: first !== undefined && second !== undefined && Math.abs(first.left - second.left) > 1,
            })
          : undefined
      // A pixel's difference is layout rounding, not a new width; keeping the old one ends the measuring.
      setWidth(previous => (previous !== undefined && next !== undefined && Math.abs(previous - next) < 1 ? previous : next))
    }
    const observer = new ResizeObserver(measure)
    observer.observe(box)
    for (const frame of box.querySelectorAll('.ph-frame-host')) observer.observe(frame)
    return () => observer.disconnect()
    // eslint-disable-next-line react-hooks/exhaustive-deps -- `signature` covers `reports`, a new array on every render.
  }, [stage, enabled, signature, projection.mode])
  return enabled ? width : undefined
}

/**
 * The page width at which every pane's frame is as wide as its renderer's content at its own size (`naturalWidth`),
 * measured from the page as it lays out: the window's width and the panes' frames, again whenever the stage or a frame
 * resizes. Undefined unless `enabled`, and while a pane's renderer reports no width of its own.
 */
export function useNaturalWidth(
  stage: {current: HTMLDivElement | null},
  projection: ProjectionController,
  enabled: boolean,
  comparing: boolean,
): number | undefined {
  const [width, setWidth] = useState<number>()
  const keys = comparing && twoPaneMode(projection.mode) ? (['before', 'after'] as const) : (['main'] as const)
  const reports = keys.map(key => projection.panes[key].width)
  const signature = JSON.stringify(reports)
  useLayoutEffect(() => {
    const box = stage.current
    if (!enabled || !box) return undefined
    const measure = () => {
      const frames = shownFrameHosts(box).map(frame => frame.getBoundingClientRect())
      const [first, second] = frames
      const next =
        frames.length === reports.length
          ? naturalWidth({
              current: document.documentElement.clientWidth,
              panes: frames.map((frame, index) => ({natural: reports[index], actual: frame.width})),
              columns: first !== undefined && second !== undefined && Math.abs(first.left - second.left) > 1,
            })
          : undefined
      setWidth(previous => (previous !== undefined && next !== undefined && Math.abs(previous - next) < 1 ? previous : next))
    }
    const observer = new ResizeObserver(measure)
    observer.observe(box)
    for (const frame of box.querySelectorAll('.ph-frame-host')) observer.observe(frame)
    return () => observer.disconnect()
    // eslint-disable-next-line react-hooks/exhaustive-deps -- `signature` covers `reports`, a new array on every render.
  }, [stage, enabled, signature, projection.mode])
  return enabled ? width : undefined
}

/** The page widths a hugging card's summary bar takes (`useSummaryWidth`), CSS px. */
export interface SummaryWidths {
  /** Every figure on one line (`summaryBarWidth`). */
  width: number
  /** Wrapped, its widest figure (`summaryBarLeast`). */
  least: number
}

declare global {
  /**
   * The summary bar's page widths (`SummaryWidths`) measured now, which a capture reads once fonts have loaded rather
   * than the marks a render may not have caught up with (`data-summary-width`, `data-summary-least`).
   */
  var projectionsSnapshotSummary: (() => SummaryWidths) | undefined
}

/** The page widths a summary bar `bar` takes (`useSummaryWidth`), measured now. */
const summaryWidths = (bar: HTMLElement): SummaryWidths => {
  const around = document.documentElement.clientWidth - bar.getBoundingClientRect().width
  return {width: Math.ceil(around + summaryBarWidth(bar)), least: Math.ceil(around + summaryBarLeast(bar))}
}

/**
 * The page widths at which the card's summary bar shows every figure on one line, and its widest figure once it wraps:
 * the window's width less the bar's, plus the bar's width so (`summaryBarWidth`, `summaryBarLeast`), again whenever the
 * bar or its figures resize, or a face finishes loading. Undefined unless `enabled`.
 */
export function useSummaryWidth(stage: {current: HTMLDivElement | null}, enabled: boolean): SummaryWidths | undefined {
  const [widths, setWidths] = useState<SummaryWidths>()
  useLayoutEffect(() => {
    const bar = stage.current?.closest('[data-snapshot-box]')?.querySelector<HTMLElement>('[data-summary-bar]')
    if (!enabled || !bar) return undefined
    globalThis.projectionsSnapshotSummary = () => summaryWidths(bar)
    const measure = () => {
      const next = summaryWidths(bar)
      // A pixel's difference is layout rounding, not a new width; keeping the old ones ends the measuring.
      setWidths(previous =>
        previous && Math.abs(previous.width - next.width) < 1 && Math.abs(previous.least - next.least) < 1 ? previous : next,
      )
    }
    const observer = new ResizeObserver(measure)
    observer.observe(bar)
    for (const figure of bar.querySelectorAll('[data-summary-measure] [data-summary-figure]')) observer.observe(figure)
    const fonts = document.fonts as FontFaceSet | undefined
    fonts?.addEventListener('loadingdone', measure)
    return () => {
      observer.disconnect()
      fonts?.removeEventListener('loadingdone', measure)
      globalThis.projectionsSnapshotSummary = undefined
    }
  }, [stage, enabled])
  return enabled ? widths : undefined
}
