// A card's own text: its kind line with the detail at its right, then its label, each cut to fit.
import {Fragment} from 'react'
import {identifier, keyed, wholeText, wrapAttribute} from '@githubnext/projections-renderer-sdk/presentation'
import type {Entity} from '@githubnext/projections-schemas'
import type {TransitionNode} from '../../graph-transition.js'
import {
  cardTextMetrics,
  cardWidthRange,
  cardTextWidth,
  contextLength,
  cutText,
  detailText,
  entityKindLine,
  kindNote,
  kindText,
  labelLinesSpan,
  leadsWithMethod,
  methodLabel,
  methodLabelLines,
  methodLineExtra,
  methodRoom,
  labelRoom as roomOnCard,
  type KindLineText,
} from '../../card-text.js'
import {cardIconRoom, hasIcon} from '../../card-icons.js'
import {metricLayout} from '../../card-metrics.js'
import {KindLine} from './cards.js'
import type {Drawing} from './drawing.js'
import {MethodPill, withoutMethod} from './svg-http-method.js'
import {relabelRise, minimumKind, minimumNote} from '../../constants/react.js'
import {rollRounded, versionColumns, versionRollRuns, type VersionColumn} from '../../version-roll.js'

/** What comes between a kind line and its note (see `KindLine`). */
const noteSeparator = ' · '

export interface CardLinesLayout {
  entity: Entity
  fileNode: boolean
  /** The card's top, from its centre. */
  top: number
  textLeft: number
  textRight: number
  metrics: ReturnType<typeof metricLayout>
  /** Where the kind line's text starts: `textLeft`, or after the card's icon (see `GraphCanvasProps.icon`). */
  kindLeft: number
  kindY: number
  labelY: number
  labelFont: object
  /** The label on its lines (see `GraphCanvasProps.labelLines`), and each revision's, Before then After. */
  shown: string[]
  labels: string[][]
  /** The request method each revision's label leads with, drawn as a pill (`GraphCanvasProps.method`), Before then After. */
  methods: (string | undefined)[]
  /** The method of the revision `shown` lays out (`entity`'s), whose pill leads it. */
  method: string | undefined
  /** The text's scale (`GraphCanvasProps.textScale`), which the pill's room is measured in. */
  textScale: number
  /** The baseline of the label's last line, in the revision with the most. */
  labelBottom: number
  /** Each revision's detail, and as drawn. */
  details: (string | undefined)[]
  shownDetails: (string | undefined)[]
  kindLine: KindLineText
  kindShown: string
  note: string
  /** How many characters `note` starts with that describe the view around the card (see `KindLineText.context`). */
  noteContext: number
  /** Text cut short on the card, for its tooltip. */
  whole: string[]
}

/**
 * Where a card's text goes: between the card's insets (a file's after its icon), above the status footer it reserves
 * in a comparison, a kind line with the detail at its right, then the label. A diff card (`card`) has its own text.
 * `reserve` is room kept free at the right of the text.
 */
export function cardLinesLayout(node: TransitionNode, entity: Entity, drawing: Drawing, card: boolean, reserve = 0): CardLinesLayout {
  const {props, kindOf} = drawing
  const {textScale} = props
  const fileNode = entity.kind === 'file'
  const {width, height} = node
  const top = -height / 2
  const textLeft = -width / 2 + (fileNode ? cardTextMetrics.fileInset : cardTextMetrics.inset)
  // `reserve` keeps room at the right of the card's top line, for an expander.
  const metrics = metricLayout(node, props.metrics, card, textScale)
  const labelRight = width / 2 - cardTextMetrics.inset - reserve
  const textRight = labelRight - metrics.reserve
  const kindLeft = textLeft + (!fileNode && hasIcon(node, props.icon) ? cardIconRoom : 0)
  const kindY = top + cardTextMetrics.firstBaseline
  const labelY = top + (fileNode ? cardTextMetrics.firstBaseline : cardTextMetrics.labelBaseline)
  const prose = props.prose?.(entity) ?? false
  const labelFont = prose ? {} : identifier
  const details = [node.before, node.after].map(side => (side ? props.detail?.(side) : undefined))
  const shownDetails = details.map(text => (text ? detailText(text) : undefined))
  const kindLine = kindOf(entity) ?? entityKindLine(entity.kind, props.kindLabel?.(entity.kind))
  const fullNote = kindNote(kindOf(entity), entity.confidence === 'inferred')
  // The kind line never runs into the detail at its right: the detail keeps room for the kind's shortest form, the
  // kind takes what is left beside it, and the note the rest. The kind is the more important label: when it doesn't
  // fit, the note goes (to the tooltip) and the kind is cut at its end.
  const kindAdvance = cardTextWidth('x', kindLine.identifier ? 'mono' : 'prose', textScale)
  const shortestKind = Math.min(kindLine.text.length, minimumKind) * kindAdvance
  const room = textRight - kindLeft
  const detailRoom = Math.floor((room - shortestKind - cardTextMetrics.detailGap) / cardTextWidth('x', 'mono', textScale))
  const fileDetails = fileNode ? shownDetails : shownDetails.map(text => (text ? cutText(text, Math.max(1, detailRoom)) : undefined))
  const detailWidth = Math.max(0, ...fileDetails.map(text => (text ? cardTextWidth(text, 'mono', textScale) : 0)))
  const besideDetail = detailWidth ? cardTextMetrics.detailGap + detailWidth : 0
  const kindRoom = room - besideDetail
  const kindShown = kindText(kindLine.text, Math.max(minimumKind, Math.floor(kindRoom / kindAdvance)))
  const kindWhole = kindShown === kindLine.text
  const noteRoom =
    Math.floor((kindRoom - kindLine.text.length * kindAdvance) / cardTextWidth('x', 'prose', textScale)) - noteSeparator.length
  // A note about the view around the card (`KindLineText.context`) moves nothing else: where the whole note doesn't
  // fit, the rest (`Inferred`) is shown as it would be without it, and it is left out.
  const context = contextLength(kindLine)
  const rest = context ? fullNote.slice(context + noteSeparator.length) : fullNote
  // A note fits whole, else cut to its room where that leaves enough of it to read, else is left out.
  const fitted = (text: string) => {
    if (text.length <= noteRoom) return text
    return noteRoom >= minimumNote ? cutText(text, noteRoom) : ''
  }
  // The whole note when it fits, else what follows its context (or all of it) fitted; none beside a kind cut short.
  const shownNote = fullNote.length <= noteRoom ? fullNote : fitted(rest || fullNote)
  const note = kindWhole ? shownNote : ''
  // Its context: all of it with the whole note, none once only what follows it is left, else whatever a cut leaves.
  const cutContext = rest ? 0 : note.length
  const noteContext = note === fullNote ? context : cutContext
  // Text longer than the card holds ends in an ellipsis, and the card's tooltip has it whole. A file has no kind line,
  // so its detail sits at the right of its path, which leaves it room.
  const besideLabel = fileNode && detailWidth ? cardTextMetrics.detailGap + detailWidth : 0
  const labelRoom = Math.floor(
    ((fileNode ? textRight : labelRight) - textLeft - besideLabel) / cardTextWidth('x', prose ? 'label' : 'mono', textScale),
  )
  const lineLimit = fileNode ? 1 : props.labelLines
  // A route's label is laid out with its method's pill in place of its method (`methodLabelLines`), where it fits, and
  // breaks by the card label wrap rule, as a diff card's label breaks (see `cardLabelWrapRoom`).
  const widest = roomOnCard(cardWidthRange.max, prose, textScale)
  const methodOf = (side: Entity) => (fileNode ? undefined : props.method?.(side))
  const linesOf = (side: Entity) => methodLabelLines(side.label, methodOf(side), labelRoom, lineLimit, textScale, widest)
  const own = linesOf(entity)
  const sides = [node.before, node.after].map(side => (side ? linesOf(side) : own))
  const shown = own.lines
  const method = own.method
  const labels = sides.map(side => side.lines)
  const methods = sides.map(side => side.method)
  const labelBottom = labelY + Math.max(...sides.map(side => labelLinesSpan(side.lines, side.method)))
  const cutDetails = details.filter((text, index) => text !== undefined && fileDetails[index] !== shownDetails[index])
  const whole = [
    !card && !fileNode && kindShown !== kindLine.text ? kindLine.text : undefined,
    // The note about the view stays out of the tooltip; the rest, cut short, is in it whole.
    !card && !fileNode && rest && note !== fullNote && note !== rest ? rest : undefined,
    ...(card ? [] : [...new Set(cutDetails)]),
    !card && shown.join('') !== methodLabel(entity.label, method, textScale) ? entity.label : undefined,
  ].filter(Boolean) as string[]
  return {
    entity,
    fileNode,
    top,
    textLeft,
    textRight,
    metrics,
    kindLeft,
    kindY,
    labelY,
    labelFont,
    shown,
    labels,
    methods,
    method,
    textScale,
    labelBottom,
    details,
    shownDetails: fileDetails,
    kindLine,
    kindShown,
    note,
    noteContext,
    whole,
  }
}

export function CardLines({node, text, reducedMotion = false}: {node: TransitionNode; text: CardLinesLayout; reducedMotion?: boolean}) {
  const {
    fileNode,
    textLeft,
    kindLeft,
    kindY,
    labelY,
    labelFont,
    shown,
    labels,
    methods,
    method,
    textScale,
    kindLine,
    kindShown,
    note,
    noteContext,
  } = text
  const relabeled = node.before && node.after && node.before.label !== node.after.label
  return (
    <>
      {!fileNode && <KindLine kind={kindLine} text={kindShown} note={note} context={noteContext} x={kindLeft} y={kindY} />}
      <CardDetail node={node} text={text} reducedMotion={reducedMotion} />
      {relabeled ? (
        // The old name rises out as the new one rises in.
        (['before', 'after'] as const).map((side, index) => {
          const y = labelY + (index ? relabelRise : 0) - relabelRise * node.local
          const opacity = index ? node.local : 1 - node.local
          const lines = labels[index] ?? []
          // Each element carries its own opacity, as the renderer checks read it: none is wrapped in a fading group.
          return (
            <Fragment key={side}>
              <MethodPill lines={lines} method={methods[index]} x={textLeft} y={y} textScale={textScale} opacity={opacity} />
              <text
                x={textLeft}
                y={y}
                {...labelFont}
                className={`node-label${fileNode ? ' file-path' : ''}`}
                {...wholeText(withoutMethod(lines, methods[index]).join(''), (index ? node.after : node.before)?.label ?? '')}
                opacity={opacity}
              >
                <LabelLines lines={lines} x={textLeft} wrap={`label-${side}`} method={methods[index]} textScale={textScale} />
              </text>
            </Fragment>
          )
        })
      ) : (
        <>
          <MethodPill lines={shown} method={method} x={textLeft} y={labelY} textScale={textScale} />
          <text
            x={textLeft}
            y={labelY}
            {...labelFont}
            className={`node-label pk-diff-text${fileNode ? ' file-path' : ''}`}
            // A label cut short says its whole text, by which it chose its font (`labelFont`).
            {...wholeText(withoutMethod(shown, method).join(''), text.entity.label)}
          >
            <LabelLines lines={shown} x={textLeft} wrap="label" method={method} textScale={textScale} />
          </text>
        </>
      )}
    </>
  )
}

/** How far a label's line stands under the line before it: the pill's pitch under a first line that leads with one. */
function lineStep(index: number, pilled: boolean): number {
  if (index === 0) return 0
  const extra = pilled && index === 1 ? methodLineExtra(cardTextMetrics.labelLine) : 0
  return cardTextMetrics.labelLine + extra
}

/**
 * A label's lines: its text, or a line under the first for each line it wraps onto, each marked part of `wrap`. A first
 * line that leads with a method's pill room (`methodLabel`) starts its text after the pill (`methodRoom`), the method
 * itself said by the pill.
 */
function LabelLines({
  lines,
  x,
  wrap,
  method,
  textScale,
}: {
  lines: readonly string[]
  x: number
  wrap: string
  method?: string | undefined
  textScale: number
}) {
  const pilled = leadsWithMethod(lines, method)
  if (lines.length === 1 && !pilled) return lines[0]
  const start = pilled ? cardTextWidth('x', 'mono', textScale) * methodRoom(method, textScale) : 0
  return keyed(lines, line => line).map(([key, line], index) => {
    const lead = pilled && index === 0
    return (
      <tspan key={key} x={x + (lead ? start : 0)} dy={lineStep(index, pilled)} {...(lines.length > 1 ? {[wrapAttribute]: wrap} : {})}>
        {lead ? line.slice(method.length).trimStart() : line}
      </tspan>
    )
  })
}

/**
 * The detail at the right of a card's kind line (a file's path line). When it differs between revisions, the two
 * crossfade, except a version (`versionColumns`) shown whole, which rolls while the card's step runs
 * (`VersionRoll`), never wider than the wider revision; with reduced motion it crossfades too.
 */
function CardDetail({node, text, reducedMotion}: {node: TransitionNode; text: CardLinesLayout; reducedMotion: boolean}) {
  const {textRight, kindY, details, shownDetails} = text
  const [was, now] = details
  const whole = shownDetails[0] === was && shownDetails[1] === now
  const rolling = !reducedMotion && whole && node.local > 0 && node.local < 1 && was !== undefined && now !== undefined
  const columns = rolling ? versionColumns(was, now) : undefined
  if (columns) return <VersionRoll columns={columns} progress={node.local} x={textRight} y={kindY} />
  return was !== now && node.before && node.after
    ? shownDetails.map((shown, index) =>
        shown ? (
          <text
            key={index ? 'after' : 'before'}
            x={textRight}
            y={kindY}
            textAnchor="end"
            {...identifier}
            className="node-detail"
            opacity={index ? node.local : 1 - node.local}
          >
            {shown}
          </text>
        ) : null,
      )
    : (shownDetails[1] ?? shownDetails[0]) && (
        <text x={textRight} y={kindY} textAnchor="end" {...identifier} className="node-detail">
          {shownDetails[1] ?? shownDetails[0]}
        </text>
      )
}

/**
 * A version change mid-roll (`versionRollRuns`), right-aligned at `x` on baseline `y`: the old characters' run, then
 * the new ones', each laid out by the browser as the plain text is, so the characters that hold still sit exactly where
 * it draws them in whatever monospace font the host gives the detail. A rolling character moves up or down by `dy`.
 * One that moves sideways while room opens or closes does so by the space after the character before it
 * (`letter-spacing`, in `ch`, the font's own advance): right-aligned, the first character's place follows from the
 * rest, and the space after the last is the run's `shift`, moving it all.
 */
function VersionRoll({columns, progress, x, y}: {columns: readonly VersionColumn[]; progress: number; x: number; y: number}) {
  const {before, after, shift} = versionRollRuns(columns, progress)
  return (
    <g className="node-detail" {...identifier} data-version-roll="" transform={`translate(${x} ${y})`}>
      {[before, after].map((run, side) => (
        <text key={side ? 'after' : 'before'} textAnchor="end" {...(side ? {'aria-hidden': true} : {})}>
          {run.map((glyph, index) => {
            const space = rollRounded(index === run.length - 1 ? -shift : (run[index + 1]?.dx ?? 0))
            return (
              <tspan
                // A run's characters are its version's columns, which never reorder between frames.
                key={`column-${String(index)}`}
                dy={rollRounded(glyph.rise - (run[index - 1]?.rise ?? 0)) || undefined}
                fillOpacity={glyph.opacity}
                style={space ? {letterSpacing: `${space}ch`} : undefined}
                data-version-glyph={glyph.role}
              >
                {glyph.text}
              </tspan>
            )
          })}
        </text>
      ))}
    </g>
  )
}
