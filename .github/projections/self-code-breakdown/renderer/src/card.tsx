import type {ReactNode} from 'react'
import {fieldLines, type ComparisonModel} from '@githubnext/projections-sdk/kit'
import {EntityCard, Fact, Facts, Swatch, ValueChange} from '@githubnext/projections-sdk/kit/react'
import {OTHER_KIND_WORDS, OTHER_NOTE_KINDS, SEGMENTS, type Segment} from './constants.js'
import {breakdownOf, lines, percent, type Breakdown} from './data.js'
import {StackedBar} from './bar.js'

type Count = 'product' | 'test' | 'other' | 'proved' | 'mutationChecked' | 'propertyTested'

/** The verification levels a card names when either revision has some, with their words. */
const VERIFIED: readonly {key: Count & Segment['key']; words: string}[] = [
  {key: 'proved', words: 'proved by Verus'},
  {key: 'mutationChecked', words: 'mutation-checked'},
  {key: 'propertyTested', words: 'property-tested'},
]
/** Fields the card draws in its own words, or that only place it. */
const DRAWN = new Set([
  'product',
  'test',
  'other',
  'proved',
  'mutationChecked',
  'propertyTested',
  'languages',
  'path',
  'group',
  'otherKinds',
])

export interface CardProps {
  id: string
  row: ComparisonModel['entities'][number]
  /** What the card shows of each count: its current value, or how it changed (diff and held panes). */
  shows: Breakdown
  /** Diff and held panes: show changed values as changes (`ValueChange`); animated: plain, as they play. */
  changes: boolean
  /** Diff mode: the change the card marks, and the Before bar drawn over the After one. */
  mark?: Parameters<typeof EntityCard>[0]['mark']
  label: string
  emphasis: number
  presence?: number
  selected: boolean
  onSelect: (id: string) => void
}

/** What an area's other lines mostly are: its largest kinds. */
function otherNote(b: Breakdown): string | undefined {
  const kinds = Object.entries(b.otherKinds).filter(([, count]) => count > 0)
  if (!kinds.length || !b.other) return undefined
  return kinds
    .toSorted(([a, x], [c, y]) => y - x || (a < c ? -1 : 1))
    .slice(0, OTHER_NOTE_KINDS)
    .map(([kind]) => OTHER_KIND_WORDS[kind] ?? kind)
    .join(', ')
}

/** A field line's count, written as the card writes counts. */
const countText = (text: string | undefined) => (text === undefined ? undefined : lines(Number(text)))

const tokens = new Map(SEGMENTS.map(entry => [entry.key, entry.token]))
const swatch = (key: Segment['key']) => <Swatch category={key} color={`var(--projections-${tokens.get(key) ?? 'color-border-emphasis'})`} />

/**
 * One area's card (or the project's): the stacked bar of its product (by verification) and test lines, then its
 * counts in a line, and how much of its product code is proved or tested beyond examples in another. A changed count
 * shows its old and new value (`ValueChange`), and so does any other changed field, by name (its languages, its other
 * lines' kinds), so a modified card always says what changed.
 */
export function BreakdownCard(props: CardProps) {
  const {row, shows, changes} = props
  const before = breakdownOf(row.before)
  const after = breakdownOf(row.after)
  const both = row.before !== undefined && row.after !== undefined
  const showsChange = changes && both
  const value = (key: Count): ReactNode =>
    showsChange && before[key] !== after[key] ? (
      <ValueChange variant="text" layout="inline" before={lines(before[key])} after={lines(after[key])} />
    ) : (
      lines(shows[key])
    )
  // The line holds every level either revision has, so it never mounts partway through a step; animated mode names a
  // level only while the bar has some, so each endpoint reads as that revision alone, in the line's reserved room.
  const verified = VERIFIED.filter(level => before[level.key] || after[level.key])
  const named = verified.filter(level => showsChange || shows[level.key] > 0)
  const note = otherNote(shows)
  const kinds = showsChange ? fieldLines(row, {object: 'otherKinds'}) : []
  const rest = showsChange ? fieldLines(row).filter(line => !DRAWN.has(line.key)) : []
  const languagesChanged = showsChange && before.languages.join(',') !== after.languages.join(',')
  // An area of only docs, fixtures or tooling (in both revisions) has no bar and no product or test counts to draw.
  const code = [before, after, shows].some(b => b.product || b.test)
  return (
    <EntityCard
      id={props.id}
      label={props.label}
      titleFont="code"
      subtitle={shows.languages.join(' · ') || undefined}
      selected={props.selected}
      onSelect={props.onSelect}
      change={row}
      emphasis={props.emphasis}
      presence={props.presence}
      mark={props.mark}
    >
      <div className="cb-body" data-reserve-line={verified.length > 0 && named.length === 0 ? '' : undefined}>
        {code && (
          <span className="cb-bars">
            {props.mark !== undefined && both && <StackedBar breakdown={before} quiet />}
            <StackedBar breakdown={shows} />
          </span>
        )}
        <p className="cb-line">
          {code && (
            <>
              <span className="cb-count">
                <strong>{value('product')}</strong> product
              </span>
              <span className="cb-count">
                {swatch('test')}
                <strong>{value('test')}</strong> test
              </span>
            </>
          )}
          <span className="cb-count cb-quiet">
            {swatch('other')}
            {value('other')} other{note && ` (${note})`}
          </span>
        </p>
        {named.length > 0 && (
          <p className="cb-line cb-reserved">
            {named.map(level => (
              <span key={level.key} className="cb-count">
                {swatch(level.key)}
                <strong>{value(level.key)}</strong> {level.words}
                <span className="cb-quiet"> {percent(shows[level.key], shows.product)}</span>
              </span>
            ))}
          </p>
        )}
        {(languagesChanged || kinds.length > 0 || rest.length > 0) && (
          <Facts>
            {languagesChanged && (
              <Fact label="Languages">
                <ValueChange variant="text" before={before.languages} after={after.languages} />
              </Fact>
            )}
            {kinds.map(line => (
              <Fact key={`other:${line.key}`} label={`Other, ${OTHER_KIND_WORDS[line.key] ?? line.key}`}>
                <ValueChange variant="text" layout="inline" before={countText(line.before)} after={countText(line.after)} />
              </Fact>
            ))}
            {rest.map(line => (
              <Fact key={line.key} label={line.key}>
                <ValueChange variant="text" before={line.before} after={line.after} members={line.members} />
              </Fact>
            ))}
          </Facts>
        )}
      </div>
    </EntityCard>
  )
}
