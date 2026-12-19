import type {Entity} from '@githubnext/projections-schemas'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import {statusFitWidth, svgStatusWidth} from './svg-status.js'
import {statusParts, type StatusFit, type StatusPart} from './emphasis.js'
import {cardIconRoom, hasIcon} from './card-icons.js'
import {metricLayout, type CardMetrics} from './card-metrics.js'
import {wrapCut, wrapText} from './wrap.js'
import {cutKeepingEnd} from './cut.js'
import {cardTextMetrics, cardWidthRange, cardWidthStep, titleLines, kindLineLength, subtitleMetrics, svgMethodMetrics} from './constants.js'
import {changeArrowGlyph} from './change-arrow.js'
export {cardTextMetrics, cardWidthRange, subtitleMetrics, kindLineLength, titleLines} from './constants.js'

/** A card's kind line, the small text above its label (see `GraphCanvasProps.kindLine` and `entityKindLine`). */
export interface KindLineText {
  /** The text as drawn; a long one is cut at its end, after its note gives way (see `kindText`). */
  text: string
  /** Draw `text` in monospace, as code (a resource type, a qualified name); sans when unset. */
  identifier?: boolean
  /**
   * Text after the kind line in sans, after a ` · ` (`aws_db_instance · Replace`); `Inferred` follows it when the
   * entity is inferred.
   */
  note?: string
  /**
   * The note describes the view around the entity, not the entity: a count of what else it shows or leaves out, which
   * differs as what a view shows differs. It is marked as context (`contextAttribute`), which the renderer checks don't
   * compare across views, and stays out of the card's tooltip.
   */
  context?: boolean
}

/**
 * An entity kind as a card shows it when the renderer gives no kind line of its own: the renderer's declared word for
 * it (`label`, `GraphCanvasProps.kindLabel`) exactly as declared, in sans ("Workspace"). Without one, a plain word or
 * phrase (`resource`, `data-source`, `message_queue`) is a category, so it reads as words in sans, its case as
 * written ("resource", "data source"; no casing is derived from it); anything code-like (dots, slashes, colons, inner
 * capitals, digits) is data, shown verbatim in mono.
 */
export function entityKindLine(kind: string, label?: string): KindLineText {
  if (label !== undefined) return {text: label}
  if (!/^[a-z]+(?:[-_ ][a-z]+)*$/u.test(kind)) return {text: kind, identifier: true}
  return {text: kind.replaceAll(/[-_]+/gu, ' ')}
}

/**
 * The room for one row of text in a card's footer band (a change line such as `Lifetime Scoped → Singleton`, above
 * the status), in card units: the card's `width` less its text inset on each side. Footer rows are centred on the
 * card (see `SvgFooterRow`), so text laid out within this keeps the inset from both sides; longer text wraps onto
 * more rows.
 */
export function cardFooterRoom(width: number): number {
  return width - 2 * cardTextMetrics.inset
}

/** The style text is drawn in on a card: code in monospace, human text in sans, and a sans label in semibold. */
export type CardTextStyle = 'mono' | 'prose' | 'label'

/** How far one character of a card text style advances, in card units at the default size. */
const styleAdvances: Record<CardTextStyle, keyof typeof cardTextMetrics> = {
  mono: 'monoAdvance',
  prose: 'proseAdvance',
  label: 'labelAdvance',
}
const advanceOf = (style: CardTextStyle): number => cardTextMetrics[styleAdvances[style]]

/** Width of `text` drawn in `style`, in card units, at `textScale` times the default size. */
export function cardTextWidth(text: string, style: CardTextStyle, textScale = 1): number {
  return text.length * advanceOf(style) * textScale
}

/** The width of a request method's pill in an SVG card (`SvgHttpMethod`): its method in code, and its padding, in whole units. */
export function svgMethodWidth(method: string, textScale = 1): number {
  return Math.ceil(cardTextWidth(method, 'mono', textScale) + 2 * svgMethodMetrics.padding)
}

/** Whether a label's first line leads with `method`'s pill room (`methodLabel`): the method, then a space. */
export function leadsWithMethod(lines: readonly string[], method: string | undefined): method is string {
  return method !== undefined && (lines[0]?.startsWith(`${method} `) ?? false)
}

/**
 * How much further than `line` apart a line that leads with a request method's pill stands from the line beside it,
 * so the two keep the pill's pitch (`svgMethodMetrics.pitch`) and the pill clears the other line's text.
 */
export function methodLineExtra(line: number): number {
  return Math.max(0, svgMethodMetrics.pitch - line)
}

/**
 * How far a graph card's label's last baseline stands under its first: `cardTextMetrics.labelLine` for each line past
 * the first, and the pill's pitch (`methodLineExtra`) under a first line that leads with one.
 */
export function labelLinesSpan(lines: readonly string[], method: string | undefined): number {
  if (lines.length <= 1) return 0
  const extra = leadsWithMethod(lines, method) ? methodLineExtra(cardTextMetrics.labelLine) : 0
  return (lines.length - 1) * cardTextMetrics.labelLine + extra
}

/**
 * How many characters of code a request method's pill and the gap after it take in a card's text (`SvgHttpMethod`):
 * a route's label is measured, wrapped and cut with that room in place of its method and space (`methodLabel`).
 */
export function methodRoom(method: string, textScale = 1): number {
  return Math.ceil((svgMethodWidth(method, textScale) + svgMethodMetrics.gap) / cardTextWidth('x', 'mono', textScale))
}

/**
 * How many characters of code a method that changed takes in a card's text, drawn as `HttpMethod` draws one with
 * `was` (`SvgHttpMethodChange`): its old pill, the kit's change arrow and its new pill, a gap between each, and the gap
 * before the path.
 */
export function changedMethodRoom(was: string, now: string, textScale = 1): number {
  const {gap} = svgMethodMetrics
  const width = svgMethodWidth(was, textScale) + gap + changeArrowGlyph.width + gap + svgMethodWidth(now, textScale) + gap
  return Math.ceil(width / cardTextWidth('x', 'mono', textScale))
}

/**
 * The method a card draws as a pill (`SvgHttpMethod`): one of at most `svgMethodMetrics.longest` characters. A longer
 * one (a route many methods share) stays part of its label's text, so no pill is wider than a card holds.
 */
export function pillMethod(method: string | undefined): string | undefined {
  return method !== undefined && method.length <= svgMethodMetrics.longest ? method : undefined
}

/**
 * A label that leads with `method` and a space (`GET /api/orders`), as a card measures it when it draws the method as
 * a pill (`pillMethod`): the method, then spaces to its pill's room (`methodRoom`), then the rest. Any other label, or
 * one whose method stays text, is itself.
 */
export function methodLabel(label: string, method: string | undefined, textScale = 1): string {
  const pilled = labelMethod(label, method)
  if (pilled === undefined) return label
  return pilled.padEnd(methodRoom(pilled, textScale)) + label.slice(pilled.length + 1)
}

/** The method a label's pill draws: `method`, where a pill holds it (`pillMethod`) and the label leads with it and a space. */
export function labelMethod(label: string, method: string | undefined): string | undefined {
  const pilled = pillMethod(method)
  return pilled !== undefined && label.startsWith(`${pilled} `) ? pilled : undefined
}

/**
 * The least width, in card units, a label that leads with `method` needs on its first line to draw it as a pill: the
 * pill's room and some of its path (`svgMethodMetrics.pathLeast`); none for a label that doesn't. A card is never sized
 * narrower, so its pill is drawn whatever width its graph's cards share.
 */
export function methodLeast(label: string, method: string | undefined, textScale = 1): number {
  const pilled = labelMethod(label, method)
  return pilled === undefined ? 0 : (methodRoom(pilled, textScale) + svgMethodMetrics.pathLeast) * cardTextWidth('x', 'mono', textScale)
}

/**
 * A label on its lines as `cardLabelLines` lays it out, with its method's pill room (`methodLabel`) kept whole, and the
 * method its first line leads with as a pill: where the label is cut on its first line (a card of one label line), only
 * the path after the room is cut. On a line with too little room for the pill and some of its path
 * (`svgMethodMetrics.pathLeast`), the label is laid out as text, its method too, and no method is drawn as a pill.
 * Given `widest` (a line of the widest card), it breaks by the card label wrap rule, as a diff card's label does.
 */
export function methodLabelLines(
  label: string,
  method: string | undefined,
  room: number,
  max: number = titleLines,
  textScale = 1,
  widest?: number,
): {lines: string[]; method: string | undefined} {
  // Where it breaks: the card label wrap rule (`cardLabelWrapRoom`) on lines of the widest card, given `widest`.
  const wrap = (text: string) => (widest === undefined ? room : cardLabelWrapRoom(text, widest, room, max))
  const pilled = labelMethod(label, method)
  if (pilled === undefined || room - methodRoom(pilled, textScale) < svgMethodMetrics.pathLeast) {
    return {lines: cardLabelLines(label, wrap(label), max), method: undefined}
  }
  const measured = methodLabel(label, pilled, textScale)
  const lines = cardLabelLines(measured, wrap(measured), max)
  const lead = pilled.padEnd(methodRoom(pilled, textScale))
  if (lines[0]?.startsWith(lead)) return {lines, method: pilled}
  return {lines: [lead + cutKeepingEnd(measured.slice(lead.length), room - lead.length)], method: pilled}
}

/** `text` cut to at most `room` characters: whole when it fits, else its start and an ellipsis. */
export function cutText(text: string, room: number): string {
  return text.length <= room ? text : `${text.slice(0, Math.max(1, room - 1))}…`
}

/**
 * Human text in sans on lines `room` card units wide: whole words fill each line (a word wider than a line is cut), and
 * text needing more than `max` lines ends its last in an ellipsis. Empty text is no lines.
 */
export function proseLines(text: string, room: number, textScale = 1, max: number = subtitleMetrics.lines): string[] {
  const fits = Math.max(1, Math.floor(room / cardTextWidth('x', 'prose', textScale)))
  const words = text.split(/\s+/u).filter(Boolean)
  const lines: string[] = []
  let line = ''
  for (const word of words) {
    const next = line ? `${line} ${word}` : word
    if (next.length <= fits) {
      line = next
      continue
    }
    if (line) lines.push(line)
    line = word
    if (lines.length === max) {
      line = ''
      break
    }
  }
  if (line) lines.push(line)
  const cut = lines.length > max || lines.join(' ').length < words.join(' ').length
  const shown = lines.slice(0, max).map(item => cutText(item, fits))
  if (cut && shown.length) {
    shown[shown.length - 1] = `${shown
      .at(-1)!
      .slice(0, Math.max(1, fits - 1))
      .replace(/\s+$/u, '')}…`
  }
  return shown
}

/** How many characters of a card's label fit on a line of a card `width` wide, with `reserve` kept free at its right. */
export function labelRoom(width: number, prose: boolean, textScale = 1, reserve = 0): number {
  return Math.floor((width - 2 * cardTextMetrics.inset - reserve) / cardTextWidth('x', prose ? 'label' : 'mono', textScale))
}

/**
 * A card's label on lines of `room` characters, by the wrap-before-truncating rule: whole on one when it fits, else
 * wrapped between its words, after its dots, slashes and other separators, or before a capital inside a camelCase name
 * or an opening bracket (see `wrapText`), onto at most `max` lines (`titleLines` by default). Only a label that needs
 * more, or a word longer than a line, is cut, keeping its end (`cutKeepingEnd`), where names that share a start tell
 * themselves apart. With `max` 1 (a file's path) a longer label is cut on its one line the same way.
 */
export function cardLabelLines(label: string, room: number, max: number = titleLines): string[] {
  if (label.length <= room) return [label]
  if (max <= 1) return [cutKeepingEnd(label, room)]
  const lines = wrapText(label, room)
  if (lines.length <= max) return lines
  // The lines before the last are the label's own start, never cut (`wrapText` stops at a line it cuts).
  const kept = lines.slice(0, max - 1)
  return [...kept, cutKeepingEnd(label.slice(kept.join('').length), room)]
}

/**
 * The fewest characters a line of a label wrapped onto at most `max` lines needs (see `cardLabelLines`): its whole
 * length when it fits in `room`, else the narrowest line that wraps it onto no more lines than `room` does, so a long
 * name takes a balanced block, not one long line and a short one.
 */
export function wrappedLabelRoom(label: string, room: number, max: number = titleLines): number {
  if (label.length <= room) return label.length
  if (max <= 1) return room
  const lines = Math.min(max, wrapText(label, room).length)
  for (let narrower = Math.ceil(label.length / lines); narrower < room; narrower++) {
    const wrapped = wrapText(label, narrower)
    // A narrower line that cuts a word the room keeps whole is no narrower block.
    if (wrapped.length <= lines && wrapCut(label, wrapped) === wrapCut(label, wrapText(label, room))) return narrower
  }
  return room
}

/**
 * The card label width rule: the width a card's label needs, in card units, drawn in `style`. A label longer than
 * `room` characters (a line of the widest card) that wraps onto at most `lines` lines needs only the widest line of the
 * balanced block it wraps onto (see `wrappedLabelRoom`); otherwise, including a label cut short at the widest card, its
 * whole length. Every graph card sizes its label by it, a revision's (`graphCardWidth`) and a diff's
 * (`diffCardText`), so a graph of long dotted names (`GraphCanvasProps.labelLines`) is as narrow in diff mode as in
 * the others.
 */
export function cardLabelWidth(label: string, style: 'mono' | 'label', room: number, lines: number = titleLines, textScale = 1): number {
  const wrapped = wrappedLabelRoom(label, room, lines)
  return wrapped < room ? wrapped * cardTextWidth('x', style, textScale) : cardTextWidth(label, style, textScale)
}

/**
 * The card label wrap rule: the characters a line of a label holds on a card whose label lines hold `fits` (both
 * counted in the label's own style), when it may wrap onto `lines` lines on lines of `room` characters (a line of the
 * widest card, see `cardWidthRange`). A label that fits the card's line stays on one line. A longer one breaks at the
 * balanced block it wraps onto (`wrappedLabelRoom`, the block `cardLabelWidth` sizes the card for) on the widest line
 * a card reaches: `room`, or this card's own `fits` where the graph's shared width is wider still (a header metric
 * on another card widens them all), so it takes no more lines than its card needs. Where it breaks then depends only on
 * the label and the card's width, which is the same at every progress, in every mode that draws the card that wide.
 * Otherwise (one line, or a word longer than a line, which no narrower block holds) it uses all the card holds, `fits`.
 */
export function cardLabelWrapRoom(label: string, room: number, fits: number, lines: number = titleLines): number {
  if (lines <= 1 || label.length <= fits) return fits
  const reach = Math.max(room, fits)
  const block = wrappedLabelRoom(label, reach, lines)
  return block < reach ? Math.min(fits, block) : fits
}

/**
 * A kind line cut to `room` characters: whole when it fits, else its start and an ellipsis (see `cutText`). A kind is
 * read from its start, so it is never cut there; a card cuts its note before its kind (see `GraphCanvasProps.kindLine`).
 */
export function kindText(text: string, room = kindLineLength): string {
  return cutText(text, Math.max(1, room))
}

/** A detail (a version) as a card shows it: at most `cardTextMetrics.detailLength` characters. */
export function detailText(text: string): string {
  return cutText(text, cardTextMetrics.detailLength)
}

/** The note after a kind line (the renderer's, then `Inferred`), or nothing. */
export function kindNote(kind: KindLineText | undefined, inferred: boolean): string {
  return [kind?.note, inferred ? 'Inferred' : undefined].filter(Boolean).join(' · ')
}

/** How many characters a kind line's note starts with that describe the view around its card (`KindLineText.context`). */
export function contextLength(kind: KindLineText | undefined): number {
  return kind?.context && kind.note ? kind.note.length : 0
}

/**
 * A kind line's note as shown, in parts: its first `context` characters, the renderer's note that describes the view
 * around the card (see `contextLength`), then the rest, `Inferred` say, which describes the card.
 */
export function noteParts(shown: string, context: number): {text: string; context: boolean}[] {
  return [
    {text: shown.slice(0, context), context: true},
    {text: shown.slice(context), context: false},
  ].filter(part => part.text)
}

/** What decides a graph card's width, besides its entity: the renderer's card text (see `GraphCanvasProps`). */
export interface GraphCardText {
  /** The renderer's kind line for an entity (`GraphCanvasProps.kindLine`); `entityKindLine` of its kind otherwise. */
  kindLine?: ((entity: Entity) => KindLineText | undefined) | undefined
  /** The renderer's declared word for a kind's kind line (`GraphCanvasProps.kindLabel`), which `entityKindLine` shows. */
  kindLabel?: ((kind: string) => string | undefined) | undefined
  /** A short code identifier right of the kind line, such as a version, cut to `cardTextMetrics.detailLength`. */
  detail?: ((entity: Entity) => string | undefined) | undefined
  /** The card's header metrics in reading order (see `GraphCanvasProps.metrics`). */
  metrics?: CardMetrics | undefined
  /** Whether an entity's label is human language, measured in semibold sans; otherwise it is measured as code. */
  prose?: ((entity: Entity) => boolean) | undefined
  /** The request method an entity's label leads with, drawn as a pill (`GraphCanvasProps.method`), which it makes room for. */
  method?: ((entity: Entity) => string | undefined) | undefined
  /** A card's icon before its kind line (`GraphCanvasProps.icon`), which the kind line makes room for. */
  icon?: ((entity: Entity) => string | undefined) | undefined
  /**
   * In a comparison, the parts of a row's status footer (the domain's wording, else the comparison's own), which the
   * card makes room for; leave it out for one revision, which has no status.
   */
  status?: ((row: EntityChange<Entity>) => readonly StatusPart[] | undefined) | undefined
  /** Whether the card shows a comparison, so its width also holds the status footer; one revision has none. */
  comparing?: boolean
  /** How the status footer holds an explanation wider than the card (`StatusFit`): `fit` widens the card for it. */
  statusFit?: StatusFit | undefined
  /**
   * Most lines a label wraps onto (`GraphCanvasProps.labelLines`, `titleLines` by default): the card then needs only
   * its widest line's width.
   */
  labelLines?: number | undefined
  /** The theme's extra-small type size over the default 12: text, and the cards that hold it, scale with it. */
  textScale?: number
}

/**
 * The width a graph card's text needs: its widest line in either revision (the kind line with its icon, its note and
 * the detail at its right, the label or its widest wrapped line, and in a comparison the status footer), between
 * `cardWidthRange.min` and `.max`, rounded up to a multiple of 4. A graph's cards share the widest of their widths
 * (see `graphCardsWidth`), the same at every progress, so no card resizes while scrubbing.
 */
export function graphCardWidth(row: EntityChange<Entity>, text: GraphCardText = {}): number {
  const m = cardTextMetrics
  const scale = text.textScale ?? 1
  const sides = [row.before, row.after].filter((side): side is Entity => side !== undefined)
  const details = sides.map(side => text.detail?.(side)).filter((value): value is string => Boolean(value))
  const detail = Math.max(0, ...details.map(value => cardTextWidth(detailText(value), 'mono', scale)))
  const iconRoom = hasIcon(row, text.icon) ? cardIconRoom : 0
  const {reserve} = metricLayout(row, text.metrics, false, scale)
  let need = 0
  for (const entity of sides) {
    const style = text.prose?.(entity) ? 'label' : 'mono'
    // A label that wraps needs only its widest line; one cut short, the widest card (the card label width rule).
    const room = labelRoom(cardWidthRange.max, style === 'label', scale)
    const method = text.method?.(entity)
    const measured = methodLabel(entity.label, method, scale)
    const label = Math.max(
      cardLabelWidth(measured, style, room, entity.kind === 'file' ? 1 : text.labelLines, scale),
      methodLeast(entity.label, method, scale),
    )
    if (entity.kind === 'file') {
      need = Math.max(need, m.fileInset + label + m.inset + reserve)
      continue
    }
    const kind = text.kindLine?.(entity) ?? entityKindLine(entity.kind, text.kindLabel?.(entity.kind))
    const note = kindNote(kind, entity.confidence === 'inferred')
    const kindWidth =
      iconRoom +
      cardTextWidth(kind.text, kind.identifier ? 'mono' : 'prose', scale) +
      (note ? cardTextWidth(` · ${note}`, 'prose', scale) : 0)
    need = Math.max(need, 2 * m.inset + Math.max(label, kindWidth + (detail ? m.detailGap + detail : 0) + reserve))
  }
  if (text.comparing) {
    const parts = text.status?.(row) ?? statusParts(row)
    need = Math.max(need, 2 * m.inset + svgStatusWidth(parts, row, scale))
    if (text.statusFit === 'fit') need = Math.max(need, statusFitWidth(parts, cardWidthStep, scale, row))
  }
  // An icon takes room of its own: the widest card is that much wider, so its text keeps the room it had.
  return Math.min(
    cardWidthRange.max + Math.ceil(iconRoom + reserve),
    Math.max(cardWidthRange.min, Math.ceil(need / cardWidthStep) * cardWidthStep),
  )
}

/**
 * How wide each row's heading is drawn were it a boundary (`boundaryHeadingWidth`), by ID, for routes to keep off
 * (`GraphTransitionOptions.headings`); none where the graph draws no boundaries (`compound` is false).
 */
export function boundaryHeadingWidths(
  rows: readonly EntityChange<Entity>[],
  compound: boolean | readonly string[],
  text: Pick<GraphCardText, 'kindLine' | 'kindLabel' | 'icon' | 'textScale'>,
): ReadonlyMap<string, number> | undefined {
  if (compound === false) return undefined
  return new Map(rows.map(row => [row.id, boundaryHeadingWidth(row, text)] as const))
}

/**
 * How wide a boundary's heading is drawn (`GroupNode`): its icon, its kind line (whole, as the diff draws it, or cut to
 * `kindLineLength`; the kind's `kindLabel` noun and its colon where none is declared) and its label, on one line after the boundary's inset, the wider of its revisions. Routes keep off
 * it (`LayoutNode.heading`).
 */
export function boundaryHeadingWidth(
  row: EntityChange<Entity>,
  text: Pick<GraphCardText, 'kindLine' | 'kindLabel' | 'icon' | 'textScale'> = {},
): number {
  const scale = text.textScale ?? 1
  const iconRoom = hasIcon(row, text.icon) ? cardIconRoom : 0
  const sides = [row.before, row.after].filter((side): side is Entity => side !== undefined)
  const widths = sides.map(entity => {
    // As `groupHeading` draws it: a declared kind line, or the kind's noun (its `kindLabel`), a word followed by a colon.
    const given = text.kindLine?.(entity)
    const kind = given ?? entityKindLine(entity.kind, text.kindLabel?.(entity.kind))
    const prefix = !given && !kind.identifier ? `${kind.text}:` : kind.text
    const kindWidth = cardTextWidth(prefix, kind.identifier ? 'mono' : 'prose', scale)
    return iconRoom + kindWidth + cardTextWidth(' ', 'prose', scale) + cardTextWidth(entity.label, 'mono', scale)
  })
  return Math.ceil(Math.max(0, ...widths))
}

/** The one width a graph's cards share: the widest any of its rows' text needs (see `graphCardWidth`). */
export function graphCardsWidth(rows: readonly EntityChange<Entity>[], text: GraphCardText = {}): number {
  return rows.reduce<number>((widest, row) => Math.max(widest, graphCardWidth(row, text)), cardWidthRange.min)
}
