// The workflow as a graph, left to right as github.com draws a run: what starts it, then a column of jobs per stage of
// their `needs`, each card sized to what it holds and laid out by the kit's layered layout, with an arrow for every
// start and every need.
import {useEffect, useMemo, useRef, useState, type CSSProperties} from 'react'
import {
  contentStart,
  focusStart,
  focusedIds,
  isChanged,
  layoutGraph,
  type ScrollStart,
  type GraphLayout,
  type LayoutEdge,
  type LayoutNode,
} from '@githubnext/projections-renderer-kit'
import {
  AbsentDomain,
  EmptyDomain,
  useCoveredPadding,
  useFitScale,
  useOpeningFloor,
  usePaintGate,
  useScrolledPadding,
  useStageZoom,
  type RendererProps,
} from '@githubnext/projections-renderer-kit/react'
import type {Entity, Relationship} from '@githubnext/projections-schemas'
import {sideAbsent, type EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import type {accepts} from './accepts.js'
import {revision, type Side} from './model.js'
import type {Frame} from './values.js'
import {TriggerCard} from './trigger.js'
import {JobCard} from './job.js'
import {Arrows, linkChange, type Link} from './arrows.js'
import {useCardSizes, useStagePadding, type Size, type Style} from './stage.js'
import {straighten} from './straighten.js'
import {changesFirst} from './order.js'

/** What the projection describes, for a revision without it (`AbsentDomain`). */
export const subjectNoun = 'workflow'

/** The workflow runs left to right, a column per stage of its needs, as github.com draws a run. */
const orientation = 'horizontal'

/** Whether a row is drawn on this side: the diff draws both revisions. */
const present = (row: EntityChange<unknown>, side: Side) =>
  side === 'diff' ? true : side === 'before' ? row.before !== undefined : row.after !== undefined

/**
 * The cards and arrows a side draws, and the graph the layout places them by. A relationship names its endpoints by
 * their extraction IDs; the cards are presented rows (a declared rename is one row for both IDs), so each endpoint is
 * resolved through the model's `entityRow` of the revision the relationship is read from.
 */
function useGraph(model: RendererProps['model'], side: Side, comparing: boolean) {
  return useMemo(() => {
    const nodes = model.entities.filter(row => present(row, side) && ['trigger', 'job'].includes(revision(row, side).kind))
    const ids = new Set(nodes.map(row => row.id))
    const links = model.relationships.flatMap((row): Link[] => {
      if (!present(row, side)) return []
      const ends = (which: 'before' | 'after') => {
        const relationship = row[which]
        if (relationship === undefined) return undefined
        const rows = model.entityRow[which]
        return {from: rows.get(relationship.from) ?? relationship.from, to: rows.get(relationship.to) ?? relationship.to}
      }
      const shown = (link: Link) => (ids.has(link.from) && ids.has(link.to) ? [link] : [])
      // The diff draws a need rewired between other jobs as its old link leaving and its new one arriving.
      const was = ends('before'),
        now = ends('after')
      if (side === 'diff' && was && now && (was.from !== now.from || was.to !== now.to)) {
        return [
          ...shown({row, key: `${row.id}:before`, part: 'before', ...was}),
          ...shown({row, key: `${row.id}:after`, part: 'after', ...now}),
        ]
      }
      const end = side === 'before' || now === undefined ? was : now
      return end ? shown({row, key: row.id, ...end}) : []
    })
    const edges = links.map((link): LayoutEdge => {
      // A changed need never shares a trunk with another, in the diff or a pane: it's drawn in its own hue.
      const change = comparing ? linkChange(link) : undefined
      const kind = revision(link.row, link.part ?? side).kind
      return {id: link.key, from: link.from, to: link.to, kind, ...(change !== undefined ? {bundle: change} : {})}
    })
    return {nodes, links, edges, comparing}
  }, [model, side, comparing])
}

/**
 * The layout of the cards at the sizes they draw at, once each is measured: only the one laid out for this very graph
 * and these sizes, so a new graph (a need added) never draws with the last one's routes, nor reports itself painted.
 */
function useLayout(graph: ReturnType<typeof useGraph>, sizes: Map<string, Size> | undefined, side: Side) {
  const [layout, setLayout] = useState<{layout: GraphLayout; sizes: Map<string, Size>; graph: ReturnType<typeof useGraph>}>()
  useEffect(() => {
    if (sizes?.size !== graph.nodes.length) return undefined
    let live = true
    const nodes = graph.nodes.flatMap((row): LayoutNode[] => {
      const size = sizes.get(row.id)
      return size ? [{id: row.id, kind: revision(row, side).kind, ...size}] : []
    })
    // A column per stage of the needs (each job in the column of its longest chain of needs from the trigger), every job
    // its own card with its own arrows, as github.com draws a run: no blocks of alike jobs, whose shared arrow would
    // reach one of them, and no junctions, which would take a column of their own.
    const options = {orientation, layering: 'depth', blocks: new Map()} as const
    void layoutGraph(nodes, graph.edges, options)
      .then(result => {
        // In a comparison, laid out again with each column's changed jobs first, at its top, so a tall workflow
        // opens on its changes rather than with them scattered past the view's edge.
        const ordered = graph.comparing ? changesFirst(result, graph.nodes, sizes) : undefined
        return ordered ? layoutGraph(nodes, graph.edges, {...options, hints: ordered.hints}) : result
      })
      .then(result => {
        if (live) setLayout({layout: straighten(result, graph.edges, sizes), sizes, graph})
      })
    return () => {
      live = false
    }
  }, [graph, sizes, side])
  return layout && layout.sizes === sizes && layout.graph === graph ? layout : undefined
}

/**
 * A GitHub Actions workflow, left to right: a start card for its events and filters, then a column of cards per stage
 * of the jobs' `needs`, so jobs nothing orders stack in one column. A job card says what it runs on, its timeout, condition,
 * environment and the actions its steps use, and a matrix job lays its runs out as a grid. In the diff, jobs, needs,
 * events and runs that arrive are highlighted and those that leave are dashed; a side-by-side pane draws its own
 * revision, tinting what differs.
 */
export function WorkflowView(props: RendererProps<typeof accepts>) {
  const {model, comparing, diff} = props
  const side: Side = !comparing ? 'after' : diff ? 'diff' : props.progress < 0.5 ? 'before' : 'after'
  const graph = useGraph(model, side, comparing)
  const strength = (row: EntityChange<Entity> | EntityChange<Relationship>) =>
    !comparing || !isChanged(row) ? 0 : props.emphasis(row, row.id)
  const frame: Frame = {props, side, comparing, strength}
  const canvas = useRef<HTMLDivElement>(null)
  const scroller = useRef<HTMLDivElement>(null)
  const sizes = useCardSizes(canvas, graph)
  const ready = useLayout(graph, sizes, side)
  usePaintGate(ready !== undefined || !graph.nodes.length)
  const bounds = ready ? {width: ready.layout.width, height: ready.layout.height} : undefined
  const floor = useOpeningFloor(scroller, ready)
  const padding = useCoveredPadding(scroller, bounds, useStagePadding())
  // Zoomed in, a content-sized stage grows to the drawn scale (see `FitOptions.drawnScale`).
  const [drawnScale, setDrawnScale] = useState(0)
  const fit = useFitScale(scroller, bounds, {padding, floor, drawnScale})
  const drawnPadding = useScrolledPadding(padding, drawnScale, fit.scale, bounds && {content: bounds.height, view: fit.height})
  // A view that opens at the text floor opens on its top left corner, the first column in view, with no card cut at its
  // edges (the kit's `contentStart`), the top row in view too: of the cards the host's focus request names (a job, or a
  // need's two jobs) or a diff's changes, where the view holds them all, else on the most of them, changed jobs first
  // (`focusStart`); else of them all.
  const focus = props.focusRequest
  const start = useMemo((): ScrollStart => {
    if (!ready) return {x: 0.5, y: 0}
    const boxes = [...ready.layout.points].flatMap(([id, point]) => {
      const size = ready.sizes.get(id)
      return size ? [{id, x: point.x - size.width / 2, y: point.y - size.height / 2, ...size}] : []
    })
    // A diff opens on its changes, unless the host names something to focus.
    const named = focusedIds(model, focus, side === 'diff')
    const cards =
      named &&
      new Set(
        [...named].flatMap(id => {
          const parts = ready.graph.links.filter(link => link.row.id === id)
          return parts.length ? parts.flatMap(link => [link.from, link.to]) : [id]
        }),
      )
    const focused = cards ? boxes.filter(box => cards.has(box.id)) : []
    const area = {x: 0, y: 0, width: ready.layout.width, height: ready.layout.height}
    // On what it focuses, the most of it where it doesn't fit the view (a phone's view of jobs fanning out of a trigger):
    // the most of the jobs it names first (a diff's changed jobs), then of the jobs at the ends of the needs it names.
    const changed = focused.filter(box => named?.has(box.id))
    return focused.length
      ? focusStart({cards: focused, changed}, area, drawnPadding, 12, 'top-left', 'horizontal')
      : contentStart(boxes, area, drawnPadding, 12, 'top-left')
  }, [ready, drawnPadding, model, focus, side])
  const {zoom, scale} = useStageZoom(scroller, props.onAction, fit.scale, {floor, start})
  if (drawnScale !== scale) setDrawnScale(scale)
  if (!graph.nodes.length) {
    // A side without the workflow file says the change adds or removes it: it isn't a workflow without jobs.
    const shown = comparing ? (side === 'diff' ? undefined : side) : undefined
    if (side !== 'diff' && sideAbsent(props.presence, shown)) {
      return <AbsentDomain presence={props.presence} side={shown} noun={subjectNoun} />
    }
    return <EmptyDomain title="No jobs">This revision of the workflow declares no jobs.</EmptyDomain>
  }
  const place = (id: string): CSSProperties => {
    const point = ready?.layout.points.get(id)
    const size = sizes?.get(id)
    return point && size ? {left: point.x - size.width / 2, top: point.y - size.height / 2} : {left: 0, top: 0, visibility: 'hidden'}
  }
  const stage: Style = {'--gha-fit-top': `${drawnPadding.top}px`, '--gha-fit-bottom': `${drawnPadding.y}px`}
  return (
    <div className="gha-view" data-side={side}>
      <div
        className="gha-scroll pk-dot-grid"
        ref={scroller}
        style={stage}
        data-projections-scroll="github-actions"
        role="region"
        aria-label="Scrollable workflow"
        tabIndex={0}
        data-zoom={zoom}
      >
        <div className="gha-zoom" style={bounds ? {width: bounds.width * scale, height: bounds.height * scale} : {}}>
          <div
            ref={canvas}
            className="gha-canvas"
            style={{
              ...(bounds ? {width: bounds.width, height: bounds.height} : {}),
              ...(scale === 1 ? {} : {transform: `scale(${scale})`}),
            }}
            data-scale={scale}
            data-projections-content=""
          >
            {ready && <Arrows layout={ready.layout} sizes={ready.sizes} links={graph.links} side={side} strength={strength} />}
            {graph.nodes.map(row => (
              <ul key={row.id} className="gha-node" data-gha-node={row.id} style={place(row.id)}>
                {revision(row, side).kind === 'trigger' ? <TriggerCard row={row} frame={frame} /> : <JobCard row={row} frame={frame} />}
              </ul>
            ))}
          </div>
        </div>
      </div>
    </div>
  )
}
