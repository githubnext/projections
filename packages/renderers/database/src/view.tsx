import {useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties} from 'react'
import {flushSync} from 'react-dom'
import {fitScale, foldMassChanges, type ComparisonModel, type ScrollStart} from '@githubnext/projections-renderer-kit'
import {
  EmptyDomain,
  Notice,
  useContentAspect,
  useFrameFill,
  useDrawnPart,
  useFrameSizing,
  useOpeningFloor,
  useStageHeightCap,
  useMassFolds,
  keptViewStyle,
  useHeldScale,
  useKeptView,
  useStageZoom,
  useKindNoun,
  type RendererProps,
} from '@githubnext/projections-renderer-kit/react'
import {rendererLimits} from '@githubnext/projections-renderer-sdk/protocol'
import {ownViewChange} from '@githubnext/projections-renderer-sdk/presentation'
import type {accepts} from './accepts.js'
import {createDatabaseTransition} from './transition.js'
import {createDatabaseDiff} from './diff.js'
import {scopeNamespaces, scopePlan} from './namespace-order.js'
import {useTextMeasure} from './measure.js'
import {withoutStatus} from './text.js'
import {admittedTagIds, DatabaseTags, tagLimit} from './tags.js'
import {changesStart, focusStart, tablesStart} from './diff-start.js'
import {Link, LinkHeads, linkCrossings, RaisedLink, raisedLinks} from './links-view.js'
import {layered} from './stacking.js'
import {linkNamer} from './link-names.js'
import {Table} from './table.js'
import {GroupHeadings, GroupOutlines} from './groups-view.js'
import {schemaDrawn} from './drawn.js'
import type {FrameLink, SchemaFrame} from './frame.js'
import type {SchemaBox} from './schema.js'
import {morphMs, morphPhase, morphSchemaFrame} from './morph.js'
import {frameHeight, useNaturalHeight, useStageBox, useViewSize} from './view-size.js'
import {FoldAliases} from './mass-folds.js'
import {moveMs, moveFrames, openingOpacity} from './constants.js'

/** The most one painted frame advances a move: a move spans at least eight frames, however long each takes. */
const moveFrameMs = moveMs / moveFrames

/**
 * The frame to draw: `frame`, or while the schema moves to a new layout of the same `document` (a new `layout`, as
 * when the scope changes or a fold opens or closes), a frame between the one drawn before and it, so cards, rows and
 * links glide to their new places, the links attached throughout. Another document, zoom, scrubbing and resizing
 * draw `frame` at once, as does everything under reduced motion. Also whether it's moving.
 */
function useFrameMorph(frame: SchemaFrame, layout: unknown, document: unknown, reducedMotion: boolean): [SchemaFrame, boolean, number] {
  const drawn = useRef(frame)
  // The frame it moves to, as the move starts: its phases set how long the move takes (`morphMs`).
  const target = useRef(frame)
  const seen = useRef({layout, document})
  // The move under way: the frame it starts from, how far it has gone (`mix`, of its time) and the layout it moves to.
  const [move, setMove] = useState<{from: SchemaFrame; mix: number; layout: unknown}>()
  // Before the move's effect, in the same commit.
  useLayoutEffect(() => {
    target.current = frame
  })
  // As the kit's `useViewMorph` does: the commit a new layout lands in draws it at rest, before it is painted, so the
  // stage's kept view (`useKeptView`) measures where its cards go; the move then starts from what was drawn before, in
  // a render before the paint. Reduced motion, turned on even mid-move, draws the new layout at once.
  useLayoutEffect(() => {
    const changed = seen.current.layout !== layout && seen.current.document === document
    seen.current = {layout, document}
    if (!changed || reducedMotion) {
      setMove(undefined)
      return undefined
    }
    // From what was drawn last, which may itself be mid-move.
    const from = drawn.current
    const duration = morphMs(from, target.current)
    let last: number | undefined
    let elapsed = 0
    let handle = 0
    const step = (now: number) => {
      // A slow frame advances the move by at most `moveFrameMs`, so the schema still glides over several painted
      // frames, rather than jumping most of the way at once after one long frame.
      elapsed += last === undefined ? 0 : Math.min(now - last, moveFrameMs)
      last = now
      const t = Math.min(1, elapsed / duration)
      // Drawn in this frame, not in a task after it: otherwise a painted frame can miss a step and the next show two.
      // The move's phases ease themselves (`morphPhase`).
      // eslint-disable-next-line @eslint-react/dom-no-flush-sync -- each step must render in its frame, before its layout and paint.
      flushSync(() => setMove(t >= 1 ? undefined : {from, mix: t, layout}))
      if (t < 1) handle = requestAnimationFrame(step)
    }
    setMove({from, mix: 0, layout})
    handle = requestAnimationFrame(step)
    return () => cancelAnimationFrame(handle)
  }, [layout, document, reducedMotion])
  // A move toward another layout than this one is stale (a new scope landing mid-move, before its effect starts the
  // next): the layout is drawn at rest, so the kept view measures where its cards go, as the kit's `useViewMorph` does.
  const current = move?.layout === layout ? move : undefined
  const shown = current ? morphSchemaFrame(current.from, frame, current.mix) : frame
  useLayoutEffect(() => {
    drawn.current = shown
  })
  // How far the cards themselves have moved (`morphPhase`): the kept view moves the drawing on their clock.
  const moved = current ? morphPhase(current.from, frame, current.mix).move : 1
  return [shown, current !== undefined, moved]
}

/**
 * The tags' style while the schema moves: drawn from the foot of the frame they glide from (`SchemaFrame.tagsTop`), and
 * offset with the drawing by the kept view (`kept`). A transform, not a margin: the stage stays the size of the layout
 * it moves to, so nothing it centres or scrolls by changes during the move or as it settles.
 */
function tagsStyle(frame: SchemaFrame, kept: CSSProperties): CSSProperties {
  if (frame.tagsTop === undefined) return kept
  return {transform: `${kept.transform ?? ''} translateY(${frame.tagsTop - frame.height}px)`.trim()}
}

/**
 * A dozen or more tables (or other siblings) removed or added together fold into one card that counts them and opens in
 * place (`useMassFolds`), so a comparison that drops a whole schema stays one frame a host can draw.
 */
export function DatabaseRenderer(given: RendererProps<typeof accepts>) {
  // Folds stay open, and the schema glides as one opens, while the same document is shown.
  const document = given.filtered === false ? undefined : (given.scope?.all ?? given.model)
  // A schema's tables share one namespace: removed together, they fold whatever their foreign keys reach.
  const folding = useMassFolds(given, document ?? given.model, {byNeighbours: false})
  // Every item's model as All draws it, with the same folds folded, which each scope takes its layout plan from.
  const noun = useKindNoun()
  const opened = [...folding.folds].flatMap(([id, fold]) => (fold.open ? [id] : [])).join('\u0000')
  const all = given.scope?.all
  const comparing = given.comparing
  const locale = given.locale
  const planned = useMemo(() => {
    if (!all || !comparing) return all
    const open = new Set(opened ? opened.split('\u0000') : [])
    return foldMassChanges(all, {open, noun, locale, byNeighbours: false}).model
  }, [all, comparing, opened, noun, locale])
  return (
    <FoldAliases value={folding.aliases}>
      <Schema props={folding.props} document={document} all={planned} />
    </FoldAliases>
  )
}

function Schema({
  props,
  document: shownDocument,
  all,
}: {
  props: RendererProps<typeof accepts>
  document: unknown
  /** Every item's model as All draws it, folds folded, when the view has scopes (`scope.all`). */
  all: ComparisonModel | undefined
}) {
  const {model, schedule, progress} = props
  const view = useRef<HTMLDivElement>(null)
  const {available, stage} = useViewSize(view)
  const sizing = useFrameSizing()
  // Fills the frame and centres the schema; a content-sized host gets the schema's own height.
  const content = useRef<HTMLDivElement>(null)
  const natural = useNaturalHeight(content)
  const diff = props.diff && props.comparing
  const links = props.controls.showRelationships !== false
  const text = useTextMeasure()
  // A single extraction has no change status to show, so its rows reserve no room for one.
  const chrome = useMemo(() => (props.comparing ? text.chrome : withoutStatus(text.chrome)), [props.comparing, text.chrome])
  // Every scope of the comparison orders its namespaces as the model of every item does, so a scope switch never swaps
  // two boxes (`namespace-order.ts`).
  const namespaces = useMemo(() => scopeNamespaces(all, diff), [all, diff])
  // And lays out with the plan of every item, so a card is as wide in each scope and a switch only moves it.
  const plan = useMemo(
    () =>
      scopePlan(all, diff, {
        available,
        links,
        ...(text.measure ? {measure: text.measure} : {}),
        chrome: diff ? text.chrome : chrome,
        namespaces,
      }),
    [all, diff, available, links, text.measure, text.chrome, chrome, namespaces],
  )
  const transition = useMemo(
    () =>
      diff
        ? undefined
        : createDatabaseTransition(model, schedule, {
            available,
            links,
            ...(text.measure ? {measure: text.measure} : {}),
            chrome,
            namespaces,
            plan,
          }),
    [diff, model, schedule, available, links, text.measure, chrome, namespaces, plan],
  )
  const union = useMemo(
    () =>
      diff
        ? createDatabaseDiff(model, {
            available,
            links,
            ...(text.measure ? {measure: text.measure} : {}),
            chrome: text.chrome,
            namespaces,
            plan,
          })
        : undefined,
    [diff, model, available, links, text.measure, text.chrome, namespaces, plan],
  )
  // Before the host's filter, every table is drawn provisionally, as a document of its own for each model: the first
  // scope the host chooses is drawn at once, and so is every new model while no filter comes (a host without one).
  const provisional = useMemo(() => ({provisional: model}), [model])
  const document = shownDocument ?? provisional
  // One frame object per progress, so a move's plan (`morphPlan`, cached by frame) is worked out once, not every tick.
  const target = useMemo(() => (union ? union.frame : transition!(progress)), [union, transition, progress])
  const [frame, moving, moved] = useFrameMorph(target, model, document, props.reducedMotion)
  const tagSource = union ?? transition!
  const admittedTags = useMemo(() => admittedTagIds(tagSource), [tagSource])
  // What it draws is the frame it settles on, not one it passes through on the way.
  useDrawnPart(useMemo(() => schemaDrawn(target, admittedTags), [target, admittedTags]))
  const crossings = useMemo(() => linkCrossings(frame), [frame])
  // The namespaces drawn as boxes, which each of their cards names to assistive technology (`groups-view.tsx`).
  const grouped = useMemo(() => new Set((frame.groups ?? []).map(group => group.name)), [frame.groups])
  // What the frame it settles on draws, as it draws it: at Before, Before's tables; in the diff, both revisions'.
  const tableCount = target.tables.filter(table => table.opacity > 0).length
  const linkCount = target.links.filter(link => link.opacity > 0).length
  // Opens with the whole schema in view, fitted to the stage (never magnified); zoom enlarges it. Every step shares
  // the transition's width and height, so the fit never changes while scrubbing.
  const width = Math.max(available, Math.ceil(frame.width))
  // A host that gives the frame the height it reports will make room for the schema's height: fit the width from the
  // first paint, not the height the frame has before the host answers.
  const room = stage && {width: stage.width, height: sizing === 'content' ? rendererLimits.maxHeight - stage.padding : stage.height}
  const fit =
    room && natural !== undefined && natural !== 0 && room.width > 0 && room.height > 0
      ? fitScale({width, height: natural}, room, {padding: 0}).scale
      : 1
  // Unless fitting would draw its smallest text below the kit's opening floor: then it opens at that, at its top left,
  // and scrolls.
  const floor = useOpeningFloor(content, tagSource)
  // It opens on its first table, a diff included: stacked at a narrow width, a large schema's top left is the gutter its
  // links run in, which can be wider than the view. Only the host's focus moves it: on one item (`--entity`, a folded
  // item's on its fold, `useMassFolds`), or on a comparison's first change (`on: 'changes'`), so a change far from the
  // top is in view. Read from the drawing when the view is placed; each comparison (tagSource) starts afresh, not where
  // the last one was.
  const opening = useRef<{tables: SchemaBox[]; bounds: SchemaBox}>({tables: [], bounds: {x: 0, y: 0, width: 0, height: 0}})
  useLayoutEffect(() => {
    opening.current = {
      tables: frame.tables.filter(table => table.opacity > openingOpacity).map(table => table.box),
      bounds: {x: 0, y: 0, width, height: natural ?? frame.height},
    }
  })
  const focus = props.focusRequest?.id
  const changes = props.focusRequest?.on === 'changes'
  const start = useMemo(
    (): ScrollStart => place =>
      (focus === undefined ? undefined : focusStart(view.current, content.current, focus, place)) ??
      (changes ? changesStart(view.current, content.current, place.scale) : undefined) ??
      tablesStart(view.current, opening.current.tables, opening.current.bounds)(place),
    // eslint-disable-next-line react-hooks/exhaustive-deps -- each comparison (tagSource) starts afresh
    [changes, tagSource, focus],
  )
  // A switch between Changes and All keeps the scale it drew while the schema moves to the new layout (the kit's
  // `useHeldScale`), so the stage doesn't refit at every size the picture passes through: it moves as one.
  const [drawnScale, setDrawnScale] = useState(0)
  const hold = useHeldScale(props.scope ? 'changes' : 'all', drawnScale, fit, {switching: false, moving})
  const {zoom, scale, keep} = useStageZoom(view, props.onAction, fit, {floor, start, ...(hold ? {hold} : {})})
  if (drawnScale !== scale) setDrawnScale(scale)
  // The zoom box, and a content-sized host's stage, take their size in the commit they are drawn in, before the kept
  // view measures the stage.
  const zoomBox = useRef<HTMLDivElement>(null)
  const frameBox = useRef<HTMLDivElement>(null)
  const cap = useStageHeightCap()
  useStageBox({view, frame: frameBox, zoom: zoomBox, content, scale, sized: sizing === 'content', padding: stage?.padding, cap})
  // The card in view stays where it is on screen across the switch while the rest move around it (the kit's
  // `useKeptView`): the stage scrolls to the new layout as it lands, and the drawing is drawn back where it was, by
  // what the cards have yet to move.
  const canvas = useRef<HTMLDivElement>(null)
  const camera = useKeptView(
    view,
    canvas,
    {
      switching: false,
      laidScope: props.scope ? 'changes' : 'all',
      morphing: moving,
      reducedMotion: props.reducedMotion,
      cards: 'data-entity-id',
    },
    keep,
  )
  // The kept view measures its offset on screen; the canvas is drawn in the scaled content, so it's offset in its units.
  const kept = keptViewStyle(camera.offset && scale > 0 ? {x: camera.offset.x / scale, y: camera.offset.y / scale} : undefined, {
    moving,
    mix: moved,
  })
  // A content-sized host gets the schema's own height (`frameHeight`).
  useFrameFill(natural === undefined || !stage ? undefined : frameHeight(natural, scale, stage.padding, cap))
  useContentAspect(natural !== undefined && natural !== 0 ? width / natural : undefined)
  useEffect(() => {
    if (props.selectedId === null) return
    view.current?.querySelector(`[data-entity-id="${CSS.escape(props.selectedId)}"]`)?.scrollIntoView({block: 'nearest', inline: 'nearest'})
  }, [props.selectedId])
  const empty = !model.entities.length
  const linkName = linkNamer(frame)
  const {resting, transit} = layered(frame)
  const lines = (union ?? transition!).lines
  const card = (table: SchemaFrame['tables'][number]) => (
    <Table key={table.change.id} table={table} props={props} diff={diff} wrap={lines} grouped={grouped} />
  )
  // A relationship drawn as several column links is one tab stop, on its first link.
  const firstOf = (link: FrameLink) =>
    frame.links.findIndex(other => other.relationship === link.relationship) === frame.links.indexOf(link)
  return (
    <div
      className="database-view pk-stage"
      ref={view}
      // The schema moves its own tables across a view change (`useFrameMorph`), not the page's glide.
      {...ownViewChange}
      data-projections-scroll="database"
      data-layout={frame.mode}
      data-zoom={zoom}
      data-diff={diff ? '' : undefined}
      data-moving={moving ? '' : undefined}
      data-moved={moving ? moved : undefined}
    >
      {text.probe}
      <div className="database-frame" ref={frameBox}>
        <div className="database-zoom" ref={zoomBox} style={{width: width * scale}}>
          <div
            className="database-content"
            ref={content}
            data-scale={scale}
            style={{width, transform: scale === 1 ? undefined : `scale(${scale})`}}
          >
            {empty && <EmptyDomain>No database entities in this {props.comparing ? 'comparison' : 'extraction'}.</EmptyDomain>}
            {!empty && (
              <p className="sr-only" role="status">
                {tableCount} tables, {linkCount} relationships shown.
              </p>
            )}
            {/* Kept while a step has no tables, so the framing never changes while scrubbing, and while a move to a view
              with none still draws the tables leaving it (drawn past the new view's bounds as they fade). */}
            {(frame.height > 0 || frame.tables.length > 0 || frame.links.length > 0) && (
              <div className="database-canvas" ref={canvas} style={{width: frame.width, height: frame.height, ...kept}}>
                <GroupOutlines groups={frame.groups ?? []} width={frame.width} height={frame.height} />
                <svg className="database-links" width={frame.width} height={frame.height} role="group" aria-label="Relationships">
                  {resting.links.map(link => (
                    <Link
                      key={link.key}
                      link={link}
                      props={props}
                      name={linkName(link)}
                      focusable={firstOf(link)}
                      diff={diff}
                      crosses={crossings.get(link.key) ?? []}
                    />
                  ))}
                  <g aria-hidden="true">
                    {raisedLinks(resting.links, props).map(link => (
                      <RaisedLink key={link.key} link={link} props={props} />
                    ))}
                  </g>
                </svg>
                <GroupHeadings groups={frame.groups ?? []} width={frame.width} height={frame.height} />
                {frame.tables.map(card)}
                <LinkHeads links={resting.links} props={props} width={frame.width} height={frame.height} />
                {/* Cards in transit and their links, over the cards that stay (decision 0114): each layer's z-index puts
                  it there, so the cards keep their order in the document. */}
                {transit.links.length > 0 && (
                  <svg
                    className="database-links database-transit-links"
                    width={frame.width}
                    height={frame.height}
                    role="group"
                    aria-label="Relationships in transit"
                  >
                    {transit.links.map(link => (
                      <Link
                        key={link.key}
                        link={link}
                        props={props}
                        name={linkName(link)}
                        focusable={firstOf(link)}
                        diff={diff}
                        crosses={crossings.get(link.key) ?? []}
                      />
                    ))}
                    <g aria-hidden="true">
                      {raisedLinks(transit.links, props).map(link => (
                        <RaisedLink key={link.key} link={link} props={props} />
                      ))}
                    </g>
                  </svg>
                )}
                {transit.links.length > 0 && (
                  <LinkHeads links={transit.links} props={props} width={frame.width} height={frame.height} transit />
                )}
              </div>
            )}
            {/* While the schema moves, the tags glide with its foot (`SchemaFrame.tagsTop`), offset with it by the kept view. */}
            <div style={tagsStyle(frame, kept)}>
              <DatabaseTags transition={tagSource} frame={frame} props={props} minWidth={frame.width} />
            </div>
            <Notice shown={Math.min(tagLimit, tagSource.tags.length)} total={tagSource.tags.length} noun="keys and indexes" />
          </div>
        </div>
      </div>
    </div>
  )
}
