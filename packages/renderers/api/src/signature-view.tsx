import {Fragment, useMemo, type ReactNode} from 'react'
import type {Entity} from '@githubnext/projections-schemas'
import {identifier, keyed, type EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import {classifyChange, type ChangeClassification} from '@githubnext/projections-renderer-kit'
import {BreakableText, Fact, Facts, Text} from '@githubnext/projections-renderer-kit/react'
import {attributeChanges, dataChanges, type AttributeChange} from './model.js'
import {
  signatureLayout,
  signatureOf,
  signatureSegments,
  signatureTokens,
  parameterBreaks,
  partsAt,
  type Segment,
  type Side,
  type Token,
} from './signature.js'

type Tone = Exclude<ChangeClassification, 'unchanged'>
const toneMarks: Partial<Record<Tone, string>> = {added: '+', removed: '−'}

/**
 * One signature line; a diff's added or removed line carries a `+` or `−` marker in its gutter. It wraps only between
 * words and separators (the kit's `BreakableText`), never inside a name.
 */
function Line({tone, signed = true, children}: {tone?: Tone | undefined; signed?: boolean; children: ReactNode}) {
  const mark = signed && tone ? toneMarks[tone] : undefined
  return (
    <pre className={`api-signature pk-label${tone ? ` ${tone}` : ''}`} {...(tone ? {'data-change-hue': tone} : {})} {...identifier}>
      {mark && (
        <span className="api-line-mark pk-label" aria-hidden="true">
          {mark}
        </span>
      )}
      {typeof children === 'string' ? <BreakableText text={children} /> : children}
    </pre>
  )
}

/** The text of the run after `index`, or nothing after the last (see `BreakableText`'s `next`). */
const nextText = (runs: readonly {text: string}[], index: number) => runs.at(index + 1)?.text ?? ''

/** Each kind of run of a changed signature's inline diff, as its element: struck where removed, marked where added. */
const segmentTags = {removed: 'del', added: 'ins', same: 'span'} as const

const segmentElement = (segment: Segment, index: number, segments: readonly Segment[]) => {
  const Tag = segmentTags[segment.kind]
  return (
    <Tag key={index} {...(Tag === 'span' ? {} : {'data-change-hue': segment.kind})}>
      <BreakableText text={segment.text} next={nextText(segments, index)} />
    </Tag>
  )
}

/**
 * Runs that wrap first between parameters (`parameterBreaks`): each part between break points is one unit, which moves
 * to the next line whole, and wraps inside only when it alone is too long, where the kit's `BreakableText` breaks it.
 * Runs with no break point are drawn as they are.
 */
function Parts<T extends {text: string}>({runs, draw}: {runs: readonly T[]; draw: (runs: readonly T[]) => ReactNode}) {
  const breaks = parameterBreaks(runs.map(run => run.text).join(''))
  if (!breaks.length) return draw(runs)
  return keyed(partsAt(runs, breaks), part => part.map(run => run.text).join('')).map(([key, part], index) => (
    <Fragment key={key}>
      {index > 0 && ' '}
      <span className="api-part">{draw(part)}</span>
    </Fragment>
  ))
}

/** A plain signature, wrapping between its parameters. */
function Plain({text}: {text: string}) {
  return <Parts runs={[{text}]} draw={runs => <BreakableText text={runs.map(run => run.text).join('')} />} />
}

/** A revision's runs, marking the ones the other revision lacks. */
function Marked({tokens}: {tokens: Token[]}) {
  return (
    <Parts
      runs={tokens}
      draw={part =>
        // Each run knows the one after it, so a line breaks between runs only where the whole part may (`BreakableText`).
        keyed(part, token => `${token.changed ? 'changed' : 'same'}:${token.text}`).map(([key, token], index) => {
          const Tag = token.changed ? 'mark' : 'span'
          return (
            <Tag key={key}>
              <BreakableText text={token.text} next={nextText(part, index)} />
            </Tag>
          )
        })
      }
    />
  )
}

/** Merged runs, wrapping between parameters. */
function Segments({segments}: {segments: readonly Segment[]}) {
  return <Parts runs={segments} draw={part => part.map(segmentElement)} />
}

/**
 * A declaration's signature in the diff: a whole added or removed line, the
 * unchanged line, or the changed line: inline with its removed and added
 * runs when most of it survives, otherwise a removed line above an added one
 * (marking scattered runs of a rewrite would only add noise).
 */
export function DiffSignature({row}: {row: EntityChange<Entity>}) {
  const before = row.before && signatureOf(row.before),
    after = row.after && signatureOf(row.after)
  const segments = useMemo(
    () => (before !== undefined && after !== undefined && before !== after ? signatureSegments(before, after) : undefined),
    [before, after],
  )
  if (after === undefined) {
    return (
      <Line tone="removed">
        <Plain text={before ?? ''} />
      </Line>
    )
  }
  if (before === undefined) {
    return (
      <Line tone="added">
        <Plain text={after} />
      </Line>
    )
  }
  if (!segments) {
    return (
      <Line>
        <Plain text={after} />
      </Line>
    )
  }
  return (
    <div className="api-signature-change">
      <p className="sr-only">
        Signature changed from “{before}” to “{after}”.
      </p>
      <div aria-hidden="true">
        {signatureLayout(segments) === 'inline' ? (
          <Line>
            <Segments segments={segments} />
          </Line>
        ) : (
          <>
            <Line tone="removed">
              <Plain text={before} />
            </Line>
            <Line tone="added">
              <Plain text={after} />
            </Line>
          </>
        )}
      </div>
    </div>
  )
}

/**
 * One revision's signature, as a side-by-side pane or an extraction shows it.
 * With emphasis, a changed signature is tinted in its change's hue (a pane
 * marks only its side's changes: removed in Before, added in After, modified
 * in both), with no sign, marking what the other revision lacks when most of
 * it survives.
 */
export function RevisionSignature({row, side, emphasized}: {row: EntityChange<Entity>; side: Side; emphasized: boolean}) {
  const own = signatureOf(row[side]!)
  const other = side === 'before' ? row.after : row.before
  const otherSignature = other && signatureOf(other)
  const tokens = useMemo(() => {
    if (!emphasized || otherSignature === undefined || otherSignature === own) return undefined
    const segments = side === 'before' ? signatureSegments(own, otherSignature) : signatureSegments(otherSignature, own)
    return signatureLayout(segments) === 'inline' ? signatureTokens(segments, side) : undefined
  }, [emphasized, own, otherSignature, side])
  const change = classifyChange(row)
  if (!emphasized || otherSignature === own || change === 'unchanged') {
    return (
      <Line>
        <Plain text={own} />
      </Line>
    )
  }
  return (
    <Line tone={change} signed={false}>
      {tokens ? <Marked tokens={tokens} /> : <Plain text={own} />}
    </Line>
  )
}

/** One attribute: its name, then its value as code, or the runs of a changed value. */
function AttributeItem({change, children}: {change: AttributeChange; children: ReactNode}) {
  return (
    <span className="api-attribute" {...(change.quiet ? {'data-quiet': ''} : {})}>
      <span className="api-attribute-name">{change.name}</span> <code className="api-attribute-value">{children}</code>
    </span>
  )
}

/**
 * A declaration's attributes after its signature (`data.attributes`): its security, the extensions its extractor keeps
 * and, quieter, its types' details (`format`, `pattern`). In the diff an attribute only one revision has is struck out
 * or underlined whole, and a changed value shows its removed and added runs in place, as the signature does; a pane marks
 * the attributes the other revision lacks or gives another value. A quiet attribute's change is drawn with less
 * emphasis, so a changed pattern never dominates its row.
 */
export function Attributes({row, side, emphasized}: {row: EntityChange<Entity>; side?: Side | undefined; emphasized: boolean}) {
  const changes = useMemo(() => attributeChanges(row.before, row.after), [row.before, row.after])
  const shown = side ? changes.filter(change => change[side] !== undefined) : changes
  if (!shown.length) return null
  return (
    <span className="api-attributes" {...identifier}>
      {shown.map(change => {
        const key = change.name
        if (side) {
          const value = change[side] ?? ''
          return (
            <AttributeItem key={key} change={change}>
              {emphasized && change.status !== 'unchanged' ? <mark>{value}</mark> : value}
            </AttributeItem>
          )
        }
        if (change.status === 'added' || change.status === 'removed') {
          const Mark = change.status === 'added' ? 'ins' : 'del'
          return (
            <Mark key={key} className="api-attribute-change" data-change-hue={change.status}>
              <span className="sr-only">{change.status === 'added' ? 'Added: ' : 'Removed: '}</span>
              <AttributeItem change={change}>{change.after ?? change.before}</AttributeItem>
            </Mark>
          )
        }
        if (change.status === 'modified') {
          return (
            <AttributeItem key={key} change={change}>
              <span className="sr-only">
                changed from “{change.before}” to “{change.after}”
              </span>
              <span aria-hidden="true">{signatureSegments(change.before ?? '', change.after ?? '').map(segmentElement)}</span>
            </AttributeItem>
          )
        }
        return (
          <AttributeItem key={key} change={change}>
            {change.after ?? change.before}
          </AttributeItem>
        )
      })}
    </span>
  )
}

/** Above this many changed fields, a row lists these and counts the rest. */
const dataChangeLimit = 6

/**
 * A changed value as text: a nonempty string, number or boolean as itself, a nonempty list of strings joined, anything
 * else (null, an empty string or list, an object) as JSON, so it still reads; nothing only for a side without the field.
 */
function valueText(value: unknown): string | undefined {
  if (value === undefined) return undefined
  if ((typeof value === 'string' && value !== '') || typeof value === 'number' || typeof value === 'boolean') return String(value)
  if (Array.isArray(value) && value.length && value.every(item => typeof item === 'string')) return value.join(', ')
  return JSON.stringify(value)
}

/**
 * One field's old value struck through, an arrow, then its new value, as the kit's `ValueChange variant="text"` draws
 * them. They are marked as parts of the row's change (`data-change-hue`), like the signature's runs. The kit marks its
 * values as changed items (`data-change`), and the kit's nesting rule would then draw the row as one holding changes, with
 * its Modified status muted.
 */
function FieldChange({before, after, code}: {before: string | undefined; after: string | undefined; code: boolean}) {
  const label = code ? identifier : {}
  return (
    <span className="pk-value-change" data-variant="text">
      {before !== undefined && (
        <del className="pk-value-mark" data-change-hue="removed">
          <span className="sr-only">was </span>
          <span {...label}>{code ? <BreakableText text={before} /> : before}</span>
        </del>
      )}
      {before !== undefined && after !== undefined && (
        <span className="pk-value-arrow" aria-hidden="true">
          →
        </span>
      )}
      {after !== undefined && (
        <ins className="pk-value-mark" data-change-hue="added">
          <span className="sr-only">{before !== undefined ? ', now ' : 'now '}</span>
          <span {...label}>{code ? <BreakableText text={after} /> : after}</span>
        </ins>
      )}
    </span>
  )
}

/**
 * What else changed in a changed declaration, under its signature: each changed `data` field (`dataChanges`) as its
 * path and its old value struck through before the new one, so a change the signature doesn't show (a description, an
 * attribute) is still visible. Its colours follow the row's `emphasis`; an unchanged row (whose values may differ within
 * a volatile tolerance) lists nothing.
 */
export function DataChanges({row, emphasis}: {row: EntityChange<Entity>; emphasis: number}) {
  const {before, after, status} = row
  const changes = useMemo(() => (before && after && status !== 'unchanged' ? dataChanges(before, after) : []), [before, after, status])
  if (!changes.length) return null
  const more = changes.length - dataChangeLimit
  return (
    <>
      <Facts labelFont="code" label="Other changes" className="api-data-changes">
        {changes.slice(0, more > 1 ? dataChangeLimit : changes.length).map(change => (
          <Fact key={change.path} label={change.path} emphasis={emphasis}>
            {/* Contract facts are code (types, attributes); other fields, such as a description, are prose. */}
            <FieldChange code={change.path.startsWith('contract.')} before={valueText(change.before)} after={valueText(change.after)} />
          </Fact>
        ))}
      </Facts>
      {more > 1 && (
        <Text variant="meta" as="p">
          and {more} more changed fields
        </Text>
      )}
    </>
  )
}
