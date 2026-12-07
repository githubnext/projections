// A card's first line when it names its kind (`EntityCard` `kind`), with the subject icon for it.
import type {ReactNode} from 'react'
import {isSubjectIconName, type SubjectIconName} from '@githubnext/projections-renderer-sdk/protocol'
import {Icon} from './icons.js'

/** A card's kind word, after its subject icon when it names one in `subjectIconNames`. */
export function KindLine({kind, icon}: {kind: ReactNode; icon: SubjectIconName | undefined}) {
  return (
    <span className="pk-entity-card-kind pk-type-kind">
      {isSubjectIconName(icon) && <Icon name={icon} className="pk-kind-icon" />}
      {kind}
    </span>
  )
}
