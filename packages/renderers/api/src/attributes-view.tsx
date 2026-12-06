import {useMemo, type ReactNode} from 'react'
import type {Entity} from '@githubnext/projections-schemas'
import {identifier, type EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import {attributeChanges, type AttributeChange} from './model.js'
import {segmentElement} from './runs.js'
import {signatureSegments, type Side} from './signature.js'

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
