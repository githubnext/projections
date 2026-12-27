// A declaration's name cell (the list's first column): its name, after its previous label where it changed, and its
// qualified name where that says more. The list's rows draw it, and so do its sizers: hidden copies of the names the
// whole list draws that a scope leaves out, so the name column is as wide in either scope (`NameSizers`).
import type {CSSProperties, HTMLAttributes} from 'react'
import type {Entity} from '@githubnext/projections-schemas'
import {identifier, ownViewChange} from '@githubnext/projections-renderer-sdk/presentation'
import {BreakableText, Replacement} from '@githubnext/projections-renderer-kit/react'
import {routeMethod} from './routes.js'
import {showsPreviousLabel, type RoutePill} from './route-pill.js'
import type {rowNames} from './row-names.js'
import {PreviousLabel} from './label-view.js'
import {DeclarationName} from './name-view.js'

/** The declaration's qualified name, when it says more than its label: `old → new` when it changed. */
function Identity({ids, labels}: {ids: string[]; labels: string[]}) {
  if (ids.every((id, index) => id === labels[index])) return null
  return (
    <code className="semantic-id" {...identifier}>
      {ids.length > 1 && ids[0] !== ids[1] ? (
        // The kit's replacement in text: `old → new` where they fit, the new one under the old (↳) where not.
        <Replacement
          text
          was={
            <del>
              <BreakableText text={ids[0] ?? ''} />
            </del>
          }
          now={
            <span>
              <span className="sr-only"> now </span>
              <BreakableText text={ids[1] ?? ''} />
            </span>
          }
        />
      ) : (
        <BreakableText text={ids.at(-1) ?? ''} />
      )}
    </code>
  )
}

/** What a name cell draws: a declaration, the label it had where it changed, and its names as the list writes them. */
export interface NameCellProps {
  entity: Entity
  previous?: Entity | undefined
  pill: RoutePill
  /** Its names as the list writes them (`rowNames`). */
  names: ReturnType<typeof rowNames>
  /** Whether it is a route, whose name leads with its request method, drawn as the kit's pill. */
  routes: boolean
  /** The head's style: its emphasis, which the kit's change pills in it fade with. */
  headStyle?: CSSProperties | undefined
  /** The SDK's selection attributes (`useSelectControl`). */
  select: HTMLAttributes<HTMLButtonElement>
  onClick: () => void
}

/** A declaration's name cell: its name, after the label it had where it changed, then its qualified name where it says more. */
export function NameCell({entity, previous, pill, names, routes, headStyle, select, onClick}: NameCellProps) {
  const {ids, qualified, short, shortRuns} = names
  const shown = previous ? [previous, entity] : [entity]
  return (
    <div className="api-declaration-name">
      <span className="api-declaration-head" style={headStyle}>
        {showsPreviousLabel(previous, entity, pill) && (
          <span className="api-previous-label">
            <span className="sr-only">Previously </span>
            <PreviousLabel previous={previous} />
            <span aria-hidden="true"> →</span>
          </span>
        )}
        <DeclarationName
          entity={entity}
          qualified={qualified}
          runs={shortRuns}
          shown={short}
          method={routes ? routeMethod(short ?? qualified ?? entity.label) : undefined}
          change={pill.change}
          was={pill.was}
          select={select}
          onClick={onClick}
        />
      </span>
      {!qualified && <Identity ids={ids} labels={shown.map(item => item.label)} />}
    </div>
  )
}

const unselectable = {}
const ignore = () => undefined

/**
 * Hidden copies of name cells (`cells`, each by its key): rows that take no height, hidden from sight, pointer, focus
 * and assistive technology, that the name column still sizes itself by. Each scope's list draws those of the whole
 * list it leaves out, so the column is as wide in either scope and a switch never rewraps a signature. They sit in one
 * holder that every scope draws, empty in All, which the page's glide leaves alone (`ownViewChange`): what it holds
 * draws nothing, so a switch neither moves it nor spends a leaving fade (of the few the glide draws) on it.
 */
export function NameSizers({cells}: {cells: readonly (Omit<NameCellProps, 'select' | 'onClick'> & {key: string})[]}) {
  return (
    <div className="api-name-sizers" aria-hidden="true" inert {...ownViewChange}>
      {cells.map(({key, ...cell}) => (
        <div key={key} className="api-name-sizer">
          <NameCell {...cell} select={unselectable} onClick={ignore} />
        </div>
      ))}
    </div>
  )
}
