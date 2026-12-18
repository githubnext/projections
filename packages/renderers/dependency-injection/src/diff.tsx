import {useId, useMemo, useRef, useState, type CSSProperties} from 'react'
import {FoldCards, ModuleFrames} from './module-cards.js'
import {frameRouting, moduleFrames} from './module-frames.js'
import {openedModules, useOpenModules} from './open-modules.js'
import {
  cardBorderOutset,
  cardFooterHeight,
  changeMark,
  classifyChange,
  describeChange,
  emphasisInset,
  contentStart,
  textPill,
} from '@githubnext/projections-renderer-kit'
import {
  CardChangeMarks,
  cardCornerRadius,
  plainBorderProps,
  EdgeOrigins,
  useBorderWidths,
  useCoveredPadding,
  useScrolledPadding,
  useFitScale,
  useDrawnPart,
  useLegend,
  useOpeningFloor,
  useStageZoom,
  type RendererProps,
  useSelectControl,
} from '@githubnext/projections-renderer-kit/react'
import type {accepts} from './accepts.js'
import {unitParts} from './model.js'
import {unitTone} from './tone.js'
import {createDiDiff, diffCardBoxes, type DiDependencyChange, type DiDiff, type DiDiffUnit} from './diff-model.js'
import {diMetrics, monoAdvance, sansAdvance} from './geometry.js'
import {lifetimePattern, markSpan} from './lifetime-mark.js'
import {
  LifetimeMark,
  LinkView,
  RaisedLinks,
  linkOrigins,
  activate,
  diLegend,
  useDiPadding,
  CapNotice,
  halfHeight,
  halfWidth,
  lifetimeDescription,
  rightX,
  routeLinks,
  unitDescription,
} from './card.js'
import {DependencyLine, DiLine, partsShown} from './diff-lines.js'
import {LifetimePill, useTextAdvances} from './lifetime-pill.js'
import {diffDrawn} from './drawn.js'
import {keyed, ownViewChange} from '@githubnext/projections-renderer-sdk/presentation'
import {entityAliasesAttribute} from '@githubnext/projections-renderer-sdk/interactions'
import type {DiFacetChange} from './facets.js'
import {ListingDiffCard} from './listing-card.js'
import {dependencySpeech, facetSpeech, unitStatusParts} from './diff-words.js'
import {compositionMargin, emptyComposition} from './constants.js'
import type {DiPicture} from './scope-morph.js'
import {Arriving, ArrivingLinks, Growing, useScopeHold, useScopeMove} from './scope-move.js'

export {dependencyWords, facetWords, unitStatusParts} from './diff-words.js'

type PartName = 'registration' | 'contract' | 'implementation' | 'whole'

/**
 * A diff card's parts partition its shape, so each is tinted with its own change: the registration is the lifetime
 * (at the kind line's right, or the lines it takes under it), the contract the rest of the kind line's rows and the
 * implementation everything below (and the contract's rows too, when it is registered as its own type).
 */
function partPaths(card: DiDiffUnit, registered: boolean, inset = 0, footer = 0): Record<PartName, string> {
  const {registration, split} = card.text
  const top = -halfHeight
  // Each part's box, kept `inset` inside the card's sides and above its status band (`footer`), which is the card's own:
  // a part's tint never lies under the card's status.
  const [left, right, bottom] = [-halfWidth + inset, halfWidth - inset, top + card.height - Math.max(inset, footer)]
  const rect = (x: number, y: number, width: number, height: number) => {
    const [x0, y0] = [Math.max(x, left), Math.max(y, top + inset)]
    const [x1, y1] = [Math.min(x + width, right), Math.min(y + height, bottom)]
    return x1 > x0 && y1 > y0 ? `M${x0} ${y0}H${x1}V${y1}H${x0}Z` : ''
  }
  const besides = registered && registration.y === 0
  // The contract is the kind line's rows: beside the registration, above it, or (registered as its own type) all of them.
  const contractBox = () => {
    if (!registered) return rect(-halfWidth, top, diMetrics.width, split)
    if (besides) return rect(-halfWidth, top, diMetrics.width - registration.width, split)
    return rect(-halfWidth, top, diMetrics.width, registration.y)
  }
  const contract = contractBox()
  const implementation = rect(-halfWidth, top + split, diMetrics.width, card.height - split)
  return {
    registration: rect(registration.x - halfWidth, top + registration.y, registration.width, registration.height),
    contract,
    implementation,
    whole: contract + implementation,
  }
}

/** A part that presents no entity besides its own. */
const presentsNothing: readonly string[] = []

/**
 * One selectable part: the entity element, a button tinted with its own
 * change under the card's text, clipped to the card's shape. Hover, focus
 * and selection tint it too, never outline it.
 */
function Part({
  id,
  part,
  d,
  label,
  clipId,
  change,
  emphasis,
  selected,
  onSelect,
  pill,
  presents = presentsNothing,
}: {
  id: string
  part: PartName
  d: string
  /** The entities the part presents besides its own (`presentedParts`), so the host's selection, hover and filter find it. */
  presents?: readonly string[]
  /** The lifetime's pill: the part's change fills `d`, its hover, focus and selection tint the pill instead. */
  pill?: ReturnType<typeof textPill> | undefined
  label: string
  clipId: string
  change: ReturnType<typeof changeMark>
  emphasis: number
  selected: boolean
  onSelect: (id: string) => void
}) {
  const selectControl = useSelectControl()
  return (
    <g
      className={`di-zone di-zone-${part} di-part`}
      data-entity-id={id}
      role="button"
      tabIndex={0}
      aria-label={label}
      {...selectControl(selected)}
      {...(presents.length ? {[entityAliasesAttribute]: JSON.stringify(presents)} : {})}
      {...change}
      style={{'--emphasis': emphasis} as CSSProperties}
      onClick={event => {
        event.stopPropagation()
        onSelect(id)
      }}
      onKeyDown={event => activate(event, () => onSelect(id))}
    >
      <title>{label}</title>
      <path className="di-part-change" clipPath={`url(#${clipId})`} d={d} />
      {pill ? (
        <LifetimePill box={pill} tint={`di-tint-${part}`} selected={selected} />
      ) : (
        <>
          <path className={`di-tint di-tint-${part}`} clipPath={`url(#${clipId})`} d={d} />
          {selected && <path className="di-zone-highlight" clipPath={`url(#${clipId})`} d={d} />}
        </>
      )}
    </g>
  )
}

/**
 * A diff card: the kit graph card's look (see the kit's `CardChangeMarks`), filled with its change's hue under a
 * strong edge, its status in a band across its bottom. The fill is drawn in slices, one per part: a part that changed
 * tints its own (so it says which entity changed), and the card tints the rest.
 */
function OneRegistrationDiffCard({
  unit: card,
  diff,
  emphasis,
  selectedId,
  onSelect,
  clipId,
  inset,
  fillInset,
}: {
  unit: DiDiffUnit
  diff: DiDiff
  /** How far a change edge (drawn at the strong width) is inset, so its outer edge is the plain border's (see `emphasisInset`). */
  inset: number
  /** How far the fill is inset: to the change edge's inner side, so the edge is the card's largest shape. */
  fillInset: number
  emphasis: (change: Parameters<RendererProps['emphasis']>[0], id?: string) => number
  selectedId: string | null
  onSelect: (id: string) => void
  clipId: string
}) {
  const unit = card.unit
  const height = card.height
  const top = -halfHeight
  const tone = unitTone(card)
  const linkEmphasis = (id: string) => emphasis({status: card.dependencies.find(item => item.id === id)?.change ?? 'unchanged'}, id)
  // A card whose only change is its links is as strong as they are.
  const strength =
    classifyChange(card) !== 'unchanged' ? emphasis(card, card.id) : Math.max(0, ...card.dependencies.map(item => linkEmphasis(item.id)))
  const selectedPart = (id?: string) => !!id && id === selectedId
  const implementationPart: PartName = unit.contract ? 'implementation' : 'whole'
  const rowOf = (id: string | undefined) => (id === undefined ? undefined : diff.row(id))
  const partMark = (id: string | undefined) => {
    const row = rowOf(id)
    return row ? changeMark(row) : {}
  }
  const partEmphasis = (id: string | undefined) => {
    const row = rowOf(id)
    return row ? emphasis(row, row.id) : 0
  }
  const facetsBy = (...names: DiFacetChange['facet'][]) => card.facets.filter(facet => names.includes(facet.facet))
  const speech = (facets: readonly DiFacetChange[], dependencies: readonly DiDependencyChange[] = []) =>
    [describeChange(card), ...facets.map(facetSpeech), ...dependencies.map(dependencySpeech)].join(', ')
  const implementationId = unit.implementationId ?? unit.serviceId ?? unit.id
  const parts: {part: PartName; id: string | undefined; changeId: string | undefined}[] = [
    ...(unit.registrationId ? [{part: 'registration' as const, id: unit.registrationId, changeId: unit.registrationId}] : []),
    ...(unit.contract ? [{part: 'contract' as const, id: unit.serviceId, changeId: unit.serviceId}] : []),
    {part: implementationPart, id: implementationId, changeId: unit.implementationId ?? unit.serviceId},
  ]
  // The fill's slices and the parts' tints, inside the change edge: the card's marked edges stay its largest shapes,
  // topmost, so its hover, focus and selection ring is never covered.
  // A card that shows its changed values or links is drawn neutral: they carry the change colors (no nesting).
  const holdsChanges =
    card.text.dependencies.length > 0 || card.text.lines.some(line => line.spans.some(span => span.tone === 'was' || span.tone === 'now'))
  const slices = tone && !holdsChanges ? parts.filter(item => !(item.id && partMark(item.changeId)['data-change'])) : []
  const slicePaths = partPaths(card, !!unit.registrationId, fillInset, tone ? cardFooterHeight : 0)
  // A lifetime at the kind line's right is a pill as wide as the browser draws it, neutral over its part's slice.
  const lifetime = card.text.lines.find(line => line.role === 'lifetime')
  const lifetimeText = lifetime?.spans.map(span => span.text).join('') ?? ''
  const text = useRef<SVGGElement>(null)
  const advanceOf = useTextAdvances(text, '.di-lifetime-label', lifetimeText, () =>
    (lifetime?.spans ?? []).reduce((sum, span) => sum + span.text.length * (span.code ? monoAdvance : sansAdvance), 0),
  )
  const lineOwners = partsShown(unit, implementationId)
  const pill = lifetime && card.text.registration.y === 0 ? textPill(rightX, top + lifetime.y, advanceOf(lifetimeText), 'end') : undefined
  return (
    <g
      transform={`translate(${card.x} ${card.y})`}
      data-unit-id={card.id}
      data-entity-id={card.id}
      data-projections-unit=""
      className={`di-card di-diff-card ${unitParts(unit).some(selectedPart) ? 'selected' : ''}${holdsChanges ? ' pk-holds-changes' : ''}`}
      {...changeMark(card)}
      style={{'--emphasis': strength} as CSSProperties}
    >
      <defs>
        <clipPath id={clipId}>
          <rect className="di-card-clip" x={-halfWidth} y={top} width={diMetrics.width} height={height} rx={cardCornerRadius} />
        </clipPath>
      </defs>
      <rect
        className="di-card-surface"
        data-projections-edge=""
        x={-halfWidth}
        y={top}
        width={diMetrics.width}
        height={height}
        rx={cardCornerRadius}
        {...plainBorderProps(tone, strength)}
      />
      {tone && (
        <g className="di-card-fill" data-change={tone}>
          {/* One path, so slices that meet leave no antialiased seam between them. */}
          {slices.length > 0 && (
            <path className="di-slice" clipPath={`url(#${clipId})`} d={slices.map(item => slicePaths[item.part]).join('')} />
          )}
        </g>
      )}

      {unit.registrationId && (
        <Part
          id={unit.registrationId}
          part="registration"
          d={slicePaths.registration}
          clipId={clipId}
          label={`Inspect registration of ${unit.contract ?? unit.implementation}, ${lifetimeDescription(unit)}, ${speech(facetsBy('lifetime'))}`}
          change={partMark(unit.registrationId)}
          emphasis={partEmphasis(unit.registrationId)}
          selected={selectedPart(unit.registrationId)}
          onSelect={onSelect}
          pill={pill}
          presents={card.presents.registration}
        />
      )}
      {unit.contract && unit.serviceId && (
        <Part
          id={unit.serviceId}
          part="contract"
          d={slicePaths.contract}
          clipId={clipId}
          label={`Inspect contract ${unit.contract}, ${speech(facetsBy('service'))}`}
          change={partMark(unit.serviceId)}
          emphasis={partEmphasis(unit.serviceId)}
          selected={selectedPart(unit.serviceId)}
          onSelect={onSelect}
        />
      )}
      <Part
        id={implementationId}
        part={implementationPart}
        d={slicePaths[implementationPart]}
        clipId={clipId}
        label={`Inspect implementation ${unit.implementation}, ${unitDescription(unit)}, ${speech(
          unit.contract ? facetsBy('implementation') : facetsBy('implementation', 'service'),
          card.dependencies,
        )}`}
        change={partMark(unit.implementationId ?? unit.serviceId)}
        emphasis={partEmphasis(unit.implementationId ?? unit.serviceId)}
        selected={selectedPart(unit.implementationId) || (!unit.contract && selectedPart(unit.serviceId))}
        onSelect={onSelect}
        presents={card.presents.implementation}
      />

      {tone && (
        <CardChangeMarks
          change={classifyChange(card) === 'unchanged' ? {status: 'modified'} : card}
          classification={tone}
          parts={unitStatusParts(card)}
          emphasis={strength}
          x={-halfWidth}
          y={top}
          width={diMetrics.width}
          height={height}
          inset={inset}
          fill={false}
        />
      )}
      <LifetimeMark
        lifetime={unit.lifetime}
        top={top + markSpan.top}
        bottom={top + card.text.markBottom}
        pattern={lifetimePattern(unit.lifetime, card.text.markBottom - markSpan.top)}
      />
      {!unit.registrationId && pill && <LifetimePill box={pill} selected={false} />}
      <g className="di-card-text" aria-hidden="true" ref={text}>
        {keyed(card.text.lines, line => `${line.role}:${line.spans.map(span => span.text).join('')}`).map(([key, line]) => (
          <DiLine
            key={key}
            line={line}
            top={top}
            lifetime={line.role === 'lifetime' ? unit.lifetime : undefined}
            owners={lineOwners[line.role]}
          />
        ))}
        {keyed(card.text.dependencies, line => line.pieces.map(piece => piece.text).join('')).map(([key, line]) => (
          <DependencyLine
            key={key}
            dependencies={card.dependencies}
            pieces={line.pieces}
            y={top + line.y}
            emphasis={linkEmphasis}
            wrap={card.text.dependencies.length > 1}
            owners={lineOwners.implementation}
          />
        ))}
      </g>
    </g>
  )
}

/** A diff card: one that lists its registrations (`ListingDiffCard`), or a one-registration card. */
function DiffCard(props: Parameters<typeof OneRegistrationDiffCard>[0]) {
  const {unit: card, diff, emphasis, selectedId, onSelect, clipId, inset, fillInset} = props
  return card.listing ? (
    <ListingDiffCard
      card={card}
      listing={card.listing}
      diff={diff}
      emphasis={emphasis}
      selectedId={selectedId}
      onSelect={onSelect}
      clipId={clipId}
      inset={inset}
      fillInset={fillInset}
      status={unitStatusParts({...card, rows: card.listing.rows.map(({row}) => row)})}
      speech={[describeChange(card), ...card.facets.map(facetSpeech), ...card.dependencies.map(dependencySpeech)].join(', ')}
    />
  ) : (
    <OneRegistrationDiffCard {...props} />
  )
}

/**
 * Diff mode: both revisions at once in the composition's own form, laid out
 * once (`createDiDiff`); the host's summary bar counts what changed. Added cards are
 * green, removed ones red, dashed and struck through, and a modified card
 * tints the parts that changed and lists what changed (old value struck
 * through, then the new one) above its status words. Links a card gained
 * or lost are listed on it, and drawn green, or red and dashed; a rewired
 * link shows both.
 */
export function DiffView(props: RendererProps<typeof accepts>) {
  const {model, emphasis, selectedId, hoveredId, onSelect, reportLegend, onAction} = props
  const scroller = useRef<HTMLDivElement>(null)
  // Opening or folding a module keeps the view on it: its scale holds and its control stays in place.
  const modules = useOpenModules(model, scroller)
  const {open, openFold, foldAgain} = modules
  const diff = useMemo(() => createDiDiff(model, open), [model, open])
  const legend = useMemo(() => diLegend(diff.runtimeResolution, diff.aliases), [diff.runtimeResolution, diff.aliases])
  useLegend(reportLegend, legend)
  const markerId = useId().replaceAll(':', '')
  const boxes = useMemo(() => diffCardBoxes(diff), [diff])
  // Arrowheads stop on the outer edge of their target card's border; change edges are inset to the same edge.
  const borders = useBorderWidths(scroller)
  const outset = cardBorderOutset(borders)
  const frames = useMemo(() => moduleFrames(diff.groups, boxes, openedModules(diff.groups, open)), [diff, boxes, open])
  // Arrows keep out of the frames of modules they neither leave nor reach.
  const routes = useMemo(
    () => routeLinks(boxes, diff.links, outset, ...frameRouting(frames, diff.groups, boxes)),
    [boxes, diff, outset, frames],
  )
  // At most `diUnitLimit` units, chosen before the layout (`diCap`).
  const units = diff.units
  const shown = new Set(units.map(unit => unit.id))
  const links = diff.links.filter(link => shown.has(link.fromId) && shown.has(link.toId))
  useDrawnPart(diffDrawn(units, links, unit => Boolean(unitTone(unit))))
  // Ringed: the hovered and selected IDs, and the card a ringed part (a registration, an implementation) belongs to.
  const ringed = [hoveredId, selectedId]
  ringed.push(...units.filter(unit => ringed.some(id => id !== null && unitParts(unit.unit).includes(id))).map(unit => unit.id))
  const selectedUnits = new Set(units.filter(unit => selectedId !== null && unitParts(unit.unit).includes(selectedId)).map(unit => unit.id))
  const bounds = useMemo(() => {
    const all = [...boxes.values(), ...frames]
    if (!all.length) return emptyComposition
    const x = Math.min(...all.map(box => box.x)) - compositionMargin
    const y = Math.min(...all.map(box => box.y)) - compositionMargin
    return {
      x,
      y,
      width: Math.max(...all.map(box => box.x + box.width)) + compositionMargin - x,
      height: Math.max(...all.map(box => box.y + box.height)) + compositionMargin - y,
    }
  }, [boxes, frames])
  // Opens fitted, everything in view, unless that would draw its text below the kit's opening floor: then it opens at
  // the floor on its top row's leftmost card (from the layout alone, never the frame's momentary size) and scrolls.
  const floor = useOpeningFloor(scroller, diff)
  const padding = useCoveredPadding(scroller, bounds, useDiPadding())
  // Zoomed in, a content-sized stage grows to the drawn scale (see `FitOptions.drawnScale`).
  const [drawnScale, setDrawnScale] = useState(0)
  const fit = useFitScale(scroller, bounds, {padding, floor, drawnScale})
  // The padding as drawn (more under a cover once it scrolls): the opening view is placed in it.
  const drawnPadding = useScrolledPadding(padding, drawnScale, fit.scale, {content: bounds.height, view: fit.height})
  // It opens on the top row's leftmost module frame, heading and all, or card.
  const start = useMemo(() => contentStart([...boxes.values(), ...frames], bounds, drawnPadding), [boxes, frames, bounds, drawnPadding])
  // A switch between Changes and All moves the cards, frames and arrows from one layout to the other, the stage keeping
  // its scale and the card in view where it was (the kit's `useHeldScale`, `useKeptView`).
  const scopeHold = useScopeHold(props.scope, drawnScale, fit.scale, modules.hold)
  const hold = scopeHold.hold
  const {zoom, scale, keep} = useStageZoom(scroller, onAction, fit.scale, {floor, start, ...(hold ? {hold} : {})})
  modules.usePlace(scale)
  if (drawnScale !== scale) setDrawnScale(scale)
  const target = useMemo<DiPicture>(() => ({units, routes, frames, bounds, arriving: new Map()}), [units, routes, frames, bounds])
  // How tall each card will be, so one a scope switch grows shows what it holds only as room opens (`Growing`).
  const heights = useMemo(() => new Map(units.map(unit => [unit.id, unit.height])), [units])
  const {
    picture,
    canvas,
    style: kept,
  } = useScopeMove(scopeHold, {
    scroller,
    keep,
    scale,
    target,
    diff,
    reducedMotion: props.reducedMotion,
    document: props.scope?.all ?? model,
  })
  const shownBounds = picture.bounds

  return (
    <div className="di-view" data-diff="">
      <CapNotice drawn={diff.represented} total={diff.total} changesLeftOut={diff.changesLeftOut} />
      <div
        className="di-scroll pk-dot-grid"
        ref={scroller}
        style={{'--pk-fit-top': `${drawnPadding.top}px`, '--pk-fit-bottom': `${drawnPadding.y}px`} as CSSProperties}
        data-projections-scroll="dependency-injection"
        role="region"
        aria-label="Scrollable dependency composition"
        tabIndex={0}
        data-zoom={zoom}
      >
        <svg
          ref={canvas}
          className="di-canvas"
          role="group"
          aria-label={`Dependency injection composition, both revisions, ${units.length} registrations`}
          viewBox={`${shownBounds.x} ${shownBounds.y} ${shownBounds.width} ${shownBounds.height}`}
          data-scale={scale}
          // It moves its own cards across a scope switch (`morphPicture`), not the page's glide.
          {...ownViewChange}
          style={{
            width: shownBounds.width * scale,
            height: shownBounds.height * scale,
            visibility: scale ? undefined : 'hidden',
            ...kept,
          }}
        >
          <ModuleFrames frames={picture.frames} onFold={foldAgain} arriving={picture.arriving} />
          <FoldCards
            units={picture.units}
            folds={diff.folds}
            open={open}
            top={unit => unit.y - halfHeight}
            onOpen={openFold}
            arriving={picture.arriving}
          />
          {picture.units
            .filter(unit => !diff.folds.has(unit.id))
            .map((unit, index) => (
              <Arriving key={unit.id} presence={picture.arriving.get(unit.id)}>
                <Growing unit={unit} height={heights.get(unit.id)} id={`${markerId}-grow-${index}`}>
                  <DiffCard
                    key={unit.id}
                    unit={unit}
                    diff={diff}
                    emphasis={emphasis}
                    selectedId={selectedId}
                    onSelect={onSelect}
                    clipId={`${markerId}-card-${index}`}
                    inset={emphasisInset(borders)}
                    fillInset={emphasisInset(borders) + borders.strong / 2}
                  />
                </Growing>
              </Arriving>
            ))}
          {links.map(link => (
            <Arriving key={link.key} presence={picture.arriving.get(link.key)}>
              <LinkView
                link={link}
                route={picture.routes.get(link.key)!}
                markerId={markerId}
                emphasis={emphasis(link, link.id)}
                labelled={selectedUnits.has(link.fromId) || selectedUnits.has(link.toId)}
                selectedId={selectedId}
                onSelect={onSelect}
                diff
              />
            </Arriving>
          ))}
          <ArrivingLinks
            links={links}
            arriving={picture.arriving}
            draw={drawn => (
              <>
                <RaisedLinks
                  links={drawn}
                  routes={picture.routes}
                  markerId={markerId}
                  ringed={ringed}
                  emphasisOf={link => emphasis(link, link.id)}
                  diff
                />
                <EdgeOrigins edges={linkOrigins(drawn, picture.routes, link => emphasis(link, link.id))} />
              </>
            )}
          />
        </svg>
      </div>
    </div>
  )
}
