// The state of a comparison's Changes scope when the comparison has no changes, in place of an empty picture.
import {useDrawnPart} from './drawn-report.js'
import {nothingDrawn} from '../drawn.js'

/**
 * What a kit renderer draws in the Changes scope of a comparison without changes (`showsNoChanges`), in place of its
 * picture. `noun` is what the projection describes (`MountOptions.subjectNoun`, for example `schema`): "No schema
 * changes", "Both revisions present the same schema." Without a noun: "No changes", "Both revisions present the same
 * items." It is neutral, as nothing changed; the host's All scope still draws every item.
 */
export function NoChanges({noun}: {noun?: string | undefined}) {
  // It says so in place of a picture: it draws nothing.
  useDrawnPart(nothingDrawn)
  return (
    <div className="empty-state" role="status" data-no-changes="">
      <h3>{noun ? `No ${noun} changes` : 'No changes'}</h3>
      <p>Both revisions present the same {noun ?? 'items'}.</p>
    </div>
  )
}
