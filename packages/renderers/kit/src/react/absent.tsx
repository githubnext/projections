// The state of a revision that doesn't have what the projection describes, in place of an empty state.
import {Fragment} from 'react'
import {identifier, type SubjectPresence} from '@githubnext/projections-renderer-sdk/presentation'
import {useDrawnPart} from './drawn-report.js'
import {nothingDrawn} from '../drawn.js'

/** At most this many missing inputs are named in an absent state. */
const absentNamed = 3

/** A missing input's last segment, which the absent state names: `v2-router.yml` for `.github/workflows/v2-router.yml`. */
const baseName = (path: string) =>
  path
    .replace(/[\\/]+$/u, '')
    .split(/[\\/]/u)
    .at(-1) ?? path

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
 * Without a noun the titles are "Not added yet", "Removed" and "Not in this revision". It names the missing inputs by
 * their file names, each with its full path as a tooltip.
 */
export function AbsentDomain({
  presence,
  side,
  noun,
}: {
  presence: Pick<SubjectPresence, 'change' | 'missing'>
  side: 'before' | 'after' | undefined
  noun?: string | undefined
}) {
  // It says what is absent in place of a picture: it draws nothing.
  useDrawnPart(nothingDrawn)
  const Noun = noun ? `${noun.charAt(0).toUpperCase()}${noun.slice(1)}` : undefined
  const transition =
    side === 'before' && presence.change === 'added' ? 'adds' : side === 'after' && presence.change === 'removed' ? 'removes' : undefined
  const title =
    transition === 'adds'
      ? Noun
        ? `${Noun} not added yet`
        : 'Not added yet'
      : transition === 'removes'
        ? Noun
          ? `${Noun} removed`
          : 'Removed'
        : noun
          ? `No ${noun} at this revision`
          : 'Not in this revision'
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
      {index === 0 ? '' : index === named.length - 1 ? ' and ' : ', '}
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
