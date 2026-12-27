// Namespaces' boxes (`groups.ts`): a dotted outline round each named namespace's tables, drawn under the relationships,
// and its heading, drawn over them on a halo of the stage, so a key that crosses the outline passes behind the words.
// Neither takes a change color: a box holds changes, it never is one (decision 0025). Both are hidden from assistive
// technology, which can't tell from a heading's place which cards are under it: each card names its namespace instead
// (`cardName` in `table.tsx`).
import {HaloText} from '@githubnext/projections-renderer-kit/react'
import type {FrameGroup} from './frame.js'
import {groupMetrics, namespaceNoun} from './constants.js'

interface GroupsProps {
  groups: readonly FrameGroup[]
  width: number
  height: number
}

export function GroupOutlines({groups, width, height}: GroupsProps) {
  if (!groups.length) return null
  return (
    <svg className="database-groups" width={width} height={height} aria-hidden="true">
      {groups.map(group => (
        <rect
          key={group.name}
          className="database-group-edge"
          data-namespace={group.name}
          opacity={group.opacity}
          x={group.box.x}
          y={group.box.y}
          width={group.box.width}
          height={group.box.height}
        />
      ))}
    </svg>
  )
}

export function GroupHeadings({groups, width, height}: GroupsProps) {
  if (!groups.length) return null
  return (
    <svg className="database-groups database-group-headings" width={width} height={height} aria-hidden="true">
      {groups.map(group => (
        // The kit's `HaloText`: a halo pass under both runs, then their letters, so the noun's halo never covers the
        // name's last letter.
        <HaloText
          key={group.name}
          className="database-group-heading"
          data-namespace={group.name}
          opacity={group.opacity}
          x={group.box.x + groupMetrics.pad}
          y={group.box.y + groupMetrics.headingBaseline}
        >
          <tspan className="database-group-name">{group.name}</tspan>
          <tspan className="database-group-kind">{namespaceNoun}</tspan>
        </HaloText>
      ))}
    </svg>
  )
}
