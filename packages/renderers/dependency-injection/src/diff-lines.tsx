import {useLayoutEffect, useRef, useState, type CSSProperties} from 'react'
import {statusIcons} from '@githubnext/projections-renderer-kit'
import {SvgIcon} from '@githubnext/projections-renderer-kit/react'
import {changedValue, changedValueOf, identifier, keyed, wrapAttribute} from '@githubnext/projections-renderer-sdk/presentation'
import {rightX, textX} from './card.js'
import {pillGap, type DiDependencyPiece, type DiSpan, type DiTextLine} from './geometry.js'
import {signIcon, signIconDrop} from './constants.js'
import type {DiDependencyChange} from './diff-model.js'

/** Each line's style: the kit graph card's (`node-kind`, `node-label`, `node-detail`), and its own class for its role. */
const lineClass: Record<DiTextLine['role'], string> = {
  contract: 'node-kind di-contract',
  self: 'node-kind di-self',
  implementation: 'node-label di-implementation',
  lifetime: 'node-detail di-lifetime-label',
  note: 'node-detail di-key',
  facet: 'node-field-key di-facet',
}

const toneClass = {was: 'di-was', arrow: 'di-arrow', now: 'di-now'} as const
/** The room a link's sign keeps before its name, two characters of the code font (`dependencyLines`): its icon's. */
const signRoom = '\u00a0\u00a0'
/** No parts named: a line shows the change of the card it is drawn on. */
const noOwners: readonly string[] = []

/**
 * The parts of a card (see `DiUnit`) whose change each line of its text shows: the lifetime is its registration's (or,
 * unregistered, its service's), the names their own parts', and the other facets any part's.
 */
export function partsShown(
  unit: {registrationId?: string | undefined; serviceId?: string | undefined; implementationId?: string | undefined},
  implementationId: string,
): Record<DiTextLine['role'], string[]> {
  const own = (...ids: (string | undefined)[]) => ids.filter((id): id is string => id !== undefined)
  return {
    lifetime: own(unit.registrationId ?? unit.serviceId),
    contract: own(unit.serviceId),
    self: own(unit.serviceId),
    implementation: own(implementationId, unit.registrationId),
    note: own(unit.registrationId),
    facet: own(unit.registrationId, unit.serviceId, unit.implementationId),
  }
}
/** The change hue of a tone's text (the kit's change variables): the old value removed, the new one added. */
const toneHue = {was: 'removed', now: 'added'} as const

/**
 * One line of a diff card's text, from the text column or ending at the card's right inset: code in the monospace
 * font, a changed value's old text struck through and its new text in the added hue.
 */
export function DiLine({
  line,
  top,
  lifetime,
  owners = noOwners,
}: {
  line: DiTextLine
  top: number
  lifetime?: string | undefined
  /** The parts of the card (a registration, a contract, an implementation) whose change the line shows. */
  owners?: readonly string[]
}) {
  const allCode = line.spans.every(span => span.code)
  const shows = owners.length ? changedValueOf(owners) : changedValue
  const span = (piece: DiSpan, index: number) => {
    const attributes = {
      ...(piece.tone ? {className: toneClass[piece.tone]} : {}),
      ...(piece.tone && piece.tone !== 'arrow' ? {'data-change-hue': toneHue[piece.tone], ...shows} : {}),
      ...(piece.code && !allCode ? identifier : {}),
    }
    return Object.keys(attributes).length ? (
      <tspan key={index} {...attributes}>
        {piece.text}
      </tspan>
    ) : (
      piece.text
    )
  }
  return (
    <text
      className={`${lineClass[line.role]} pk-diff-text${line.role === 'lifetime' && lifetime ? ` ${lifetime}` : ''}`}
      x={line.anchor === 'end' ? rightX : textX}
      y={top + line.y}
      {...(line.anchor === 'end' ? {textAnchor: 'end'} : {})}
      {...(allCode ? identifier : {})}
      {...(line.wrap ? {[wrapAttribute]: line.wrap} : {})}
    >
      {line.spans.length === 1 && !line.spans[0]!.tone ? line.spans[0]!.text : line.spans.map(span)}
    </text>
  )
}

/**
 * One line of links a unit gained and lost, named after the cards they point at, from the text column; a name too long
 * for a line continues on the next. Each link's first piece leads with its change's icon
 * (packages/renderers/README.md#change-marks: never a text `+` or `−`), drawn in the room its sign keeps (`signRoom`)
 * where the line, as laid out, puts that room.
 */
export function DependencyLine({
  dependencies,
  pieces,
  y,
  emphasis,
  wrap,
  owners = noOwners,
}: {
  /** The card's part whose links these are (its implementation). */
  owners?: readonly string[]
  dependencies: readonly DiDependencyChange[]
  pieces: readonly DiDependencyPiece[]
  y: number
  emphasis: (id: string) => number
  /** Whether the links take more than one line, which may continue a name from the line before. */
  wrap: boolean
}) {
  const signs = useRef(new Map<number, SVGTSpanElement>())
  const [signsAt, setSignsAt] = useState<ReadonlyMap<number, number>>(new Map())
  // Read after every layout, and kept when it reads the same: the line's font is known only once it is drawn.
  // eslint-disable-next-line react-hooks/exhaustive-deps -- no dependencies: it reads the line this render committed
  useLayoutEffect(() => {
    const at = new Map<number, number>()
    try {
      for (const [index, element] of signs.current) at.set(index, element.getStartPositionOfChar(0).x)
    } catch {
      // Not laid out (an undrawn frame has no glyph positions): no icons until it is.
      return
    }
    // eslint-disable-next-line react-hooks/set-state-in-effect -- the line as laid out is the input, read before paint
    setSignsAt(current => (current.size === at.size && [...at].every(([index, x]) => current.get(index) === x) ? current : at))
  })
  return (
    <>
      <text className="di-dependencies" x={textX} y={y} {...(wrap ? {[wrapAttribute]: 'dependencies'} : {})}>
        <title>{dependencies.map(item => `${item.change === 'added' ? '+' : '−'} ${item.name}`).join(', ')}</title>
        {keyed(pieces, piece => dependencies[piece.index]?.key ?? piece.text).map(([key, piece], index) => {
          const dependency = dependencies[piece.index]!
          return (
            <tspan
              key={key}
              className="di-dependency"
              data-change={dependency.change}
              {...(owners.length ? changedValueOf(owners) : changedValue)}
              dx={index ? pillGap : 0}
              style={{'--emphasis': emphasis(dependency.id)} as CSSProperties}
            >
              {piece.sign && (
                <tspan
                  className="di-dependency-sign-room"
                  ref={element => {
                    if (element) signs.current.set(index, element)
                    else signs.current.delete(index)
                  }}
                >
                  {signRoom}
                </tspan>
              )}
              <tspan className="di-dependency-name" {...identifier}>
                {piece.text}
              </tspan>
            </tspan>
          )
        })}
      </text>
      {pieces.map((piece, index) => {
        const x = signsAt.get(index)
        const dependency = dependencies[piece.index]
        if (x === undefined || !piece.sign || !dependency) return null
        const style: CSSProperties & Record<'--emphasis', number> = {'--emphasis': emphasis(dependency.id)}
        return (
          <g key={`${dependency.key}:sign`} className="di-dependency-sign" data-change-hue={dependency.change} style={style}>
            <SvgIcon name={statusIcons[dependency.change]} variant="bare" x={x} y={y - signIcon + signIconDrop} size={signIcon} />
          </g>
        )
      })}
    </>
  )
}
