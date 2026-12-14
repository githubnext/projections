// How the snapshot page frames the stage, the legend and the summary bar (`SnapshotSettings.frame`).

import {useLayoutEffect, useRef, useState, type CSSProperties, type ReactNode} from 'react'
import {keptPaneSelector, ProjectionLegend, ProjectionStage, twoPaneMode, type ProjectionController} from '@githubnext/projections-host'
import {ScopedRoot} from '@githubnext/projections-host/ui/components'
import {SummaryBar} from '@githubnext/projections-host/ui'
import type {SnapshotSettings} from './settings.js'
import {pairedHeight, requestedWidth} from './hug.js'

export interface SnapshotFrameProps {
  projection: ProjectionController
  settings: SnapshotSettings
  comparing: boolean
  failure: string | undefined
  labels: {before: ReactNode; after: ReactNode} | undefined
}

/** A hairline in the theme's quiet rule colour: the card's edge and the rules between its sections. */
const hairline = '1px solid var(--projections-color-border)'

/**
 * The snapshot page in its frame: `card`, one rounded card with a hairline edge on no background (or the matte),
 * the stage on top, then the legend and the summary bar, each ruled off by a hairline and drawn flat inside it;
 * `none`, the stage alone, edge to edge; `page`, the Inspector's look: the stage edge to edge, then the legend and the
 * summary bar as bands below it. A hugging card (`hug`) gives its stage the height the renderer asks for (with two
 * panes, what both need in their arrangement: `pairedHeight`), and at least `tall`, at most the page's, so the card
 * ends where the content's stage padding does.
 */
export function SnapshotFrame({projection, settings, comparing, failure, labels}: SnapshotFrameProps) {
  const {frame} = settings
  const stageBox = useRef<HTMLDivElement>(null)
  const paired = usePairedHeight(
    stageBox,
    projection,
    Boolean(settings.hug && frame === 'card' && comparing && twoPaneMode(projection.mode)),
  )
  const wide = useRequestedWidth(stageBox, projection, Boolean(settings.hug && frame === 'card'), comparing)
  // The page's own background shows outside the card's corners: none, so they are transparent, or the matte.
  useLayoutEffect(() => {
    if (frame !== 'card') return undefined
    const root = document.documentElement
    root.style.background = settings.matte ?? 'transparent'
    return () => {
      root.style.background = ''
    }
  }, [frame, settings.matte])
  const main: CSSProperties = {
    ...projection.themeStyle,
    boxSizing: 'border-box',
    height: '100vh',
    display: 'flex',
    flexDirection: 'column',
    overflow: 'hidden',
    color: 'var(--projections-color-fg)',
    fontFamily: 'var(--projections-font-family)',
  }
  const alert = failure ? (
    <p role="alert" style={{margin: 0, padding: 12}}>
      {failure}
    </p>
  ) : undefined
  // Its panes are labelled as the Inspector's are: a chip over each pane's top corner.
  const stage = (legend: boolean) => (
    <ProjectionStage
      projection={projection}
      fill
      legend={legend}
      paneLabels="chips"
      // A snapshot is captured only once every pane has painted without a failure, so no status shows in it; a renderer
      // contract diagnostic isn't drawn into the image either.
      renderStatus={null}
      {...(labels ? {labels} : {})}
    />
  )
  const mode = comparing ? projection.mode : 'extraction'

  if (frame === 'none') {
    return (
      <ScopedRoot colorMode={settings.theme} className="pi pi-snapshot">
        <main id="snapshot" data-mode={mode} data-frame="none" style={{...main, background: 'var(--projections-color-bg)'}}>
          {alert ?? <div style={{flex: 1, minHeight: 0}}>{stage(false)}</div>}
        </main>
      </ScopedRoot>
    )
  }

  if (frame === 'page') {
    return (
      <ScopedRoot colorMode={settings.theme} className="pi pi-snapshot">
        <main id="snapshot" data-mode={mode} data-frame="page" style={{...main, background: 'var(--projections-color-bg)'}}>
          {alert ?? (
            <>
              <div style={{flex: 1, minHeight: 0}}>{stage(true)}</div>
              {/* The summary bar, as every view has it: totals per kind, and a comparison's changes. */}
              <SummaryBar projection={projection} />
            </>
          )}
        </main>
      </ScopedRoot>
    )
  }

  // Two panes keep their own cards, set in from the card's edge.
  const inset = comparing && twoPaneMode(projection.mode) ? 12 : 0
  const hugged = !settings.hug ? undefined : inset ? paired : projection.panes.main.height
  // At least `tall`, once the renderer has asked: `--png` gives a stage the content's own height when it asked for less.
  const height = hugged === undefined || settings.tall === undefined ? hugged : Math.max(hugged, settings.tall)
  const grow = hugged === undefined ? 1 : '0 1 auto'
  return (
    <ScopedRoot colorMode={settings.theme} className="pi pi-snapshot" style={{background: 'transparent'}}>
      {/* A pixel of room, so the card's anti-aliased edge is never cut by the image's. */}
      <main id="snapshot" data-mode={mode} data-frame="card" style={{...main, padding: 1}}>
        <div
          className="pi-snapshot-card"
          style={{
            flex: grow,
            minHeight: 0,
            display: 'flex',
            flexDirection: 'column',
            boxSizing: 'border-box',
            border: hairline,
            borderRadius: 'var(--projections-radius-lg)',
            overflow: 'clip',
            background: 'var(--projections-color-surface-raised)',
          }}
        >
          {alert ?? (
            <>
              {/* The height and page width the renderer asks for, so a capture can tell when the page cuts its content off. */}
              <div
                ref={stageBox}
                data-requested-height={hugged}
                data-requested-width={wide}
                style={{flex: grow, minHeight: 0, padding: inset, ...(height === undefined ? {} : {height})}}
              >
                {stage(false)}
              </div>
              <ProjectionLegend
                projection={projection}
                style={{flexShrink: 0, padding: '8px 10px', borderTop: hairline, background: 'transparent'}}
              />
              <div style={{flexShrink: 0, borderTop: hairline, padding: '2px 4px'}}>
                <SummaryBar
                  projection={projection}
                  className="pj:h-6 pj:border-0 pj:bg-transparent pj:[--pj-summary-surface:var(--pj-surface-raised)] pj:px-0.5"
                />
              </div>
            </>
          )}
        </div>
      </main>
    </ScopedRoot>
  )
}

/** The stage's shown frame hosts: not the before pane it keeps, hidden, while one frame shows. */
const shownFrameHosts = (box: HTMLElement) =>
  [...box.querySelectorAll<HTMLElement>('.ph-frame-host')].filter(frame => !frame.closest(keptPaneSelector))

/**
 * The height a stage of two panes asks for (`pairedHeight`), measured from the page as it lays out: its own box and its
 * panes' frames, again whenever either resizes. Undefined unless `enabled`.
 */
function usePairedHeight(stage: {current: HTMLDivElement | null}, projection: ProjectionController, enabled: boolean): number | undefined {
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
function useRequestedWidth(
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
