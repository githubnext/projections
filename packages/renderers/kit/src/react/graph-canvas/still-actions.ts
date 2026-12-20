import {useMemo} from 'react'
import type {Entity} from '@githubnext/projections-schemas'
import {useMedium} from '../shell/frame.js'
import type {GraphCanvasProps} from './props.js'

/**
 * In a still image (`useMedium`), what opens a card says what it stands for but opens nothing: its action keeps its
 * label and loses its expander, so no card reserves room for one or draws it (`expanderRoom`, `EntityCard`).
 */
export function useStillActions(props: GraphCanvasProps): GraphCanvasProps {
  const still = useMedium() === 'static'
  const {syntheticAction} = props
  const actions = useMemo(
    () =>
      still && syntheticAction
        ? (entity: Entity) => {
            const action = syntheticAction(entity)
            return action && {label: action.label}
          }
        : syntheticAction,
    [still, syntheticAction],
  )
  return still ? {...props, syntheticAction: actions} : props
}
