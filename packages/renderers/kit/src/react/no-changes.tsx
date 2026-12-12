// The state of a comparison's Changes scope when the comparison has no changes, in place of an empty picture.
import {noChangesWords, type NoChangesSubject} from '@githubnext/projections-renderer-sdk/presentation'
import {useDrawnPart} from './drawn-report.js'
import {nothingDrawn} from '../drawn.js'

/**
 * What a kit renderer draws in the Changes scope of a comparison without changes (`showsNoChanges`), in place of its
 * picture: the SDK's `noChangesWords` for `projection` (`init.projection`), which the host's summary and the CLI say
 * too. With the definition's noun (`presentation.noun`): "No workflow changes"; without it, its title: "No changes
 * tracked by “CI”". It is neutral, as nothing changed; the host's All scope still draws every item.
 */
export function NoChanges({projection}: {projection: NoChangesSubject}) {
  // It says so in place of a picture: it draws nothing.
  useDrawnPart(nothingDrawn)
  const {heading, detail} = noChangesWords(projection)
  return (
    <div className="empty-state" role="status" data-no-changes="">
      <h3>{heading}</h3>
      <p>{detail}</p>
    </div>
  )
}
