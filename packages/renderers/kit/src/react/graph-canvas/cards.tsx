// Parts of a drawn card: its kind line, boundary heading, status footer and diff lines.
import {Fragment} from 'react'
import {
  changedValue,
  changedValueOf,
  contextAttribute,
  identifier,
  keyed,
  kindAttribute,
  kindNoteAttribute,
  labelRun,
  wrapAttribute,
} from '@githubnext/projections-renderer-sdk/presentation'
import type {Entity} from '@githubnext/projections-schemas'
import type {TransitionNode} from '../../graph-transition.js'
import {entityKindLine, kindText, noteParts, type KindLineText} from '../../card-text.js'
import type {DiffCardLine, DiffCardSpan, DiffCardText} from '../../diff-card/metrics.js'
import {excerptAttribute} from '../../cut.js'
import {crossfaded} from '@githubnext/projections-renderer-sdk/crossover'
import {DiffLineMethod} from './svg-http-method.js'
import {SvgIcon} from '../icons.js'
import {statusIcons} from '../../emphasis.js'
import {statusIconTop, svgIcon} from '../../svg-status.js'

export function displayed(node: TransitionNode, mix = node.local): Entity {
  return crossfaded(node, mix)!
}

/** Marks a card's kind label and the note after it for the renderer checks (see `kindAttribute`). */
const kindAttributes = {[kindAttribute]: ''} as const
const kindNoteAttributes = {[kindNoteAttribute]: ''} as const
/** A note that describes the view around the card rather than the card (see `KindLineText.context`). */
const contextNoteAttributes = {...kindNoteAttributes, [contextAttribute]: ''} as const
/** A kind line's note span's attributes: a note about the view around the card is a context note. */
const kindNoteOf = (span: Pick<DiffCardSpan, 'context'>) => (span.context ? contextNoteAttributes : kindNoteAttributes)
/** A changed value's attributes, naming the value it is part of where its line says which. */
const changedValueFor = (line: Pick<DiffCardLine, 'of'>) => (line.of ? changedValueOf(line.of) : changedValue)

/**
 * A card's kind line: the renderer's (a resource type, say) or the entity kind, as it fits, then its note, whose first
 * `context` characters describe the view around the card (see `KindLineText.context`).
 */
export function KindLine(props: {kind: KindLineText; text: string; note: string; context: number; x: number; y: number}) {
  return (
    <text x={props.x} y={props.y} className="node-kind">
      <tspan {...kindAttributes} {...(props.kind.identifier ? identifier : {})}>
        {props.text}
      </tspan>
      {keyed(noteParts(props.note ? ` · ${props.note}` : '', props.context && props.context + ' · '.length), part =>
        String(part.context),
      ).map(([key, part]) => (
        <tspan key={key} {...(part.context ? contextNoteAttributes : kindNoteAttributes)}>
          {part.text}
        </tspan>
      ))}
    </text>
  )
}

/** A boundary's heading prefix: `module: ` by default, or the renderer's kind line. */
export function groupHeading(given: KindLineText | undefined, fallback: string, whole = false, label?: string) {
  const fromEntity = entityKindLine(fallback, label)
  if (!given && !fromEntity.identifier) return `${fromEntity.text}: `
  const kind = given ?? fromEntity
  return (
    <>
      <tspan className="node-kind" {...kindAttributes} {...(kind.identifier ? identifier : {})}>
        {whole ? kind.text : kindText(kind.text)}
      </tspan>{' '}
    </>
  )
}

/**
 * The font a diff card span sets: a label run's on a line mixing code and text (an identifier for code, the label's
 * sans for text), marked as that run (`labelRun`), as a card in the other comparison modes sets it; none otherwise.
 */
function spanFont(span: DiffCardSpan): object {
  if (!span.format) return {}
  return {...(span.format === 'code' ? identifier : {}), ...labelRun(span.format)}
}

/**
 * A diff card's text, laid out whole by `diffCardText`: each line in its own style, values struck or added, and a
 * label mixing code and text run by run, each run in its own font. A line holding only a note that describes the view
 * around the card is marked as context whole, its paint with it.
 */
export function DiffCardLines({card, top, left, fieldOffset = 0}: {card: DiffCardText; top: number; left: number; fieldOffset?: number}) {
  const tones = {was: 'pk-svg-was', now: 'pk-svg-now', arrow: 'pk-svg-arrow', note: 'node-note', sign: 'pk-svg-sign-room'} as const
  // A code run is marked as code itself: a tone sets its own font (a note's is sans), and a line in sans doesn't give it.
  return (
    <g className="node-text">
      {/* A line's key is its text as read, its method's pill's included (`keyed` numbers any that repeat). */}
      {keyed(card.lines, line => `${line.method ? `${line.method.name} ` : ''}${line.spans.map(span => span.text).join('')}`).map(
        ([key, line]) => {
          const baseline = top + line.y + (line.className.startsWith('node-field-') ? fieldOffset : 0)
          // A list member's sign: its change's icon in the room its line keeps at its start.
          const sign = line.spans[0]?.tone === 'sign' ? line.spans[0].sign : undefined
          return (
            <Fragment key={key}>
              {line.method && (
                <DiffLineMethod
                  method={line.method}
                  x={left + line.method.x}
                  baseline={top + line.y}
                  // A relabeled route's old title is struck through: its own pill is too, muted.
                  struck={line.spans.some(span => span.tone === 'was')}
                />
              )}
              {sign && (
                <g className="pk-svg-sign" data-change-hue={sign}>
                  <SvgIcon name={statusIcons[sign]} variant="bare" x={left + line.x} y={statusIconTop(baseline)} size={svgIcon} />
                </g>
              )}
              <text
                x={left + line.x}
                y={baseline}
                className={line.className.startsWith('node-label') ? `${line.className} pk-diff-text` : line.className}
                {...(line.anchor ? {textAnchor: line.anchor} : {})}
                {...(line.identifier ? identifier : {})}
                {...(line.wrap ? {[wrapAttribute]: line.wrap} : {})}
                {...(line.excerpt ? {[excerptAttribute]: ''} : {})}
                {...(line.spans.every(span => span.context) ? {[contextAttribute]: ''} : {})}
              >
                {keyed(line.spans, span => `${span.tone ?? ''}:${span.text}`).map(([at, span]) =>
                  span.tone ? (
                    <tspan
                      key={at}
                      className={tones[span.tone]}
                      {...spanFont(span)}
                      {...(span.tone === 'note' && line.className === 'node-kind' ? kindNoteOf(span) : {})}
                      {...(span.tone === 'was' || span.tone === 'now' || span.changed ? changedValueFor(line) : {})}
                      {...(span.font === 'code' ? identifier : {})}
                    >
                      {span.text}
                    </tspan>
                  ) : (
                    <tspan
                      key={at}
                      {...(line.className === 'node-kind' ? kindAttributes : {})}
                      {...(span.font === 'code' && !line.identifier ? identifier : {})}
                      {...spanFont(span)}
                    >
                      {span.text}
                    </tspan>
                  ),
                )}
              </text>
            </Fragment>
          )
        },
      )}
    </g>
  )
}
