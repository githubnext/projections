import {PERCENT, SEGMENTS} from './constants.js'
import {lines, segmentLines, type Breakdown} from './data.js'

/** The segments a bar stacks: product, by how far it is verified, then test. Other lines are counted, not drawn. */
const DRAWN = SEGMENTS.filter(segment => segment.key !== 'other')

/**
 * One stacked bar, as wide as its card: an area's product lines (by verification, strongest first) then its test
 * lines, each segment its share of the two, so every bar reads as the area's split whatever its size. Other lines
 * (fixtures, docs, generated…) are left out, so the test data a parser's fixtures hold doesn't drown its code. Each
 * segment carries its category, so the checks read its color as a category, not a change; `role="img"` says the
 * counts in words.
 */
export function StackedBar({breakdown, quiet = false}: {breakdown: Breakdown; quiet?: boolean}) {
  const parts = DRAWN.map(segment => ({segment, count: segmentLines(breakdown, segment)})).filter(part => part.count > 0)
  const whole = parts.reduce((sum, part) => sum + part.count, 0)
  const words = parts.map(({segment, count}) => `${segment.label} ${lines(count)}`).join(', ')
  return (
    <span className="cb-bar" data-quiet={quiet ? '' : undefined} role="img" aria-label={words || 'No product or test lines'}>
      {parts.map(({segment, count}) => (
        <span
          key={segment.key}
          className="cb-segment"
          data-hatched={segment.hatched ? '' : undefined}
          data-projections-category={segment.key}
          style={{width: `${(count / whole) * PERCENT}%`, backgroundColor: `var(--projections-${segment.token})`}}
        />
      ))}
    </span>
  )
}
