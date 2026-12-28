// The detail at the right of a card's kind line, as it changes between revisions.
import {identifier} from '@githubnext/projections-renderer-sdk/presentation'
import type {TransitionNode} from '../../graph-transition.js'
import {rollRounded, versionColumns, versionRollRuns, type VersionColumn} from '../../version-roll.js'
import {toldApartFades} from '../../told-apart.js'
import {useHeldPane} from '../shell/frame.js'
import type {CardLinesLayout} from './card-lines.js'

/**
 * The detail at the right of a card's kind line (a file's path line). When it differs between revisions, the two
 * crossfade, except a version (`versionColumns`) shown whole, which rolls while the card's step runs
 * (`VersionRoll`), never wider than the wider revision; with reduced motion it crossfades too. A detail the comparison
 * writes more precisely than a revision alone does (`GraphCanvasProps.detailAlone`) crossfades through its texts
 * (`toldApartFades`) as far as its change is shown (`told`), so wherever nothing is highlighted, as at Before and
 * After, it reads as that revision alone writes it; a held pane writes it as the comparison does.
 */
export function CardDetail({
  node,
  text,
  reducedMotion,
  told,
}: {
  node: TransitionNode
  text: CardLinesLayout
  reducedMotion: boolean
  /** How far the change's values are written as told apart (`toldShare`). */
  told: number
}) {
  const {textRight, kindY, details, shownDetails} = text
  const held = useHeldPane() !== undefined
  const aloneDetails = held ? shownDetails : text.aloneDetails
  const [was, now] = details
  const whole = shownDetails[0] === was && shownDetails[1] === now
  const own = shownDetails.every((shown, index) => shown === aloneDetails[index])
  const rolling = !reducedMotion && whole && own && node.local > 0 && node.local < 1 && was !== undefined && now !== undefined
  const columns = rolling ? versionColumns(was, now) : undefined
  if (columns) return <VersionRoll columns={columns} progress={node.local} x={textRight} y={kindY} />
  const [before, after] = shownDetails
  if (was !== now && before !== undefined && after !== undefined && node.before && node.after) {
    const fades = toldApartFades(
      {told: before, alone: aloneDetails[0] ?? before},
      {told: after, alone: aloneDetails[1] ?? after},
      node.local,
      told,
    )
    // A detail's texts are its stages, which never reorder between frames.
    return fades.map(({text: shown, opacity}, at) => (
      <text key={`stage-${String(at)}`} x={textRight} y={kindY} textAnchor="end" {...identifier} className="node-detail" opacity={opacity}>
        {shown}
      </text>
    ))
  } else if (was !== now && node.before && node.after) {
    // A detail only one revision has fades in or out.
    return aloneDetails.map((shown, index) =>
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
  }
  const shown = aloneDetails[1] ?? aloneDetails[0]
  return (
    shown && (
      <text x={textRight} y={kindY} textAnchor="end" {...identifier} className="node-detail">
        {shown}
      </text>
    )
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
