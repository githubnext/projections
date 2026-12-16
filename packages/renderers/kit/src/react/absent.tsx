// The state of a revision that doesn't have what the projection describes, in place of an empty state.
import {Fragment} from 'react'
import {identifier, type SubjectPresence} from '@githubnext/projections-renderer-sdk/presentation'
import {useDrawnPart} from './drawn-report.js'
import {nothingDrawn} from '../drawn.js'
import {absentNamed} from '../constants/react.js'

/** A missing input's last segment, which the absent state names: `v2-router.yml` for `.github/workflows/v2-router.yml`. */
const baseName = (path: string) =>
  path
    .replace(/[\\/]+$/u, '')
    .split(/[\\/]/u)
    .at(-1) ?? path

/** What comes before the name at `index` of `count` in a list read as words: nothing, a comma, or `and` before the last. */
function separatorBefore(index: number, count: number): string {
  if (index === 0) return ''
  return index === count - 1 ? ' and ' : ', '
}

/**
 * The change that leaves a pane without its subject, and what the comparison does to it there: Before's pane lacks what
 * the comparison adds, After's what it removes.
 */
const lackedBy: Record<'before' | 'after', {change: SubjectPresence['change']; transition: 'adds' | 'removes'}> = {
  before: {change: 'added', transition: 'adds'},
  after: {change: 'removed', transition: 'removes'},
}

/** An absent pane's title: not added yet where the comparison adds it, removed where it removes it, else not in this revision. */
function absentTitle(transition: 'adds' | 'removes' | undefined, noun: string | undefined, label: string | undefined): string {
  if (transition === 'adds') return label ? `${label} not added yet` : 'Not added yet'
  if (transition === 'removes') return label ? `${label} removed` : 'Removed'
  return noun ? `No ${noun} at this revision` : 'Not in this revision'
}

/**
 * The state of a pane whose revision doesn't have what the projection describes (`SubjectPresence`), in place of an
 * empty state that would say it is empty. `side` is the pane's revision (`before` or `after`; undefined for one
 * extraction) and `noun` what the projection describes (`MountOptions.subjectNoun`, for example `workflow`):
 *
 * - Before a change that adds it: "Workflow not added yet", "`v2-router.yml` doesn't exist at this revision. This
 *   change adds it."
 * - After a change that removes it: "Workflow removed", "… This change removes it."
 * - Otherwise (absent on both sides, or one extraction): "No workflow at this revision".
 *
 * A title starts with `label`, the noun as it starts a title, exactly as declared ("Workflow"); without one, with the
 * noun as written ("workflow not added yet"): no casing is derived from it. Without a noun the titles are "Not added
 * yet", "Removed" and "Not in this revision". It names the missing inputs by their file names, each with its full path
 * as a tooltip.
 */
export function AbsentDomain({
  presence,
  side,
  noun,
  label = noun,
}: {
  presence: Pick<SubjectPresence, 'change' | 'missing'>
  side: 'before' | 'after' | undefined
  noun?: string | undefined
  /** The noun as it starts a title, exactly as declared ("Workflow"); the noun as written by default. */
  label?: string | undefined
}) {
  // It says what is absent in place of a picture: it draws nothing.
  useDrawnPart(nothingDrawn)
  const lacks = side ? lackedBy[side] : undefined
  const transition = lacks?.change === presence.change ? lacks.transition : undefined
  const title = absentTitle(transition, noun, label)
  // Only what this revision lacks: the other side may lack other inputs.
  const missing = presence.missing[side ?? 'after'] ?? []
  const named = missing.slice(0, absentNamed).map(path => ({
    key: path,
    content: (
      <code className="pk-code" title={path} {...identifier}>
        {baseName(path)}
      </code>
    ),
  }))
  if (missing.length > absentNamed) named.push({key: '', content: <>{missing.length - absentNamed} more</>})
  // Each name after the first follows its separator: `a, b and c`.
  const listed = named.map(({key, content}, index) => (
    <Fragment key={key}>
      {separatorBefore(index, named.length)}
      {content}
    </Fragment>
  ))
  const one = missing.length === 1
  return (
    <div className="empty-state" role="status" data-presence={presence.change}>
      <h3>{title}</h3>
      <p>
        {missing.length ? (
          <>
            {listed} {one ? "doesn't" : "don't"} exist at this revision.
          </>
        ) : (
          <>What this projection describes doesn&apos;t exist at this revision.</>
        )}
        {transition && ` This change ${transition} ${one || !missing.length ? 'it' : 'them'}.`}
      </p>
    </div>
  )
}
