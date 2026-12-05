// The graph canvas's folds of mass changes: a dozen or more sibling cards removed (or added) together drawn as one card
// that counts them and opens in place (`foldMassChanges`).
import {useMemo} from 'react'
import type {Entity} from '@githubnext/projections-schemas'
import {isMassFold} from '../../mass-fold.js'
import {useMassFolds as useFolding} from '../mass-folds.js'
import type {GraphCanvasProps} from './props.js'

/**
 * The canvas's props with mass changes folded (`useMassFolds`): besides the model, schedule, emphasis, selection and
 * focus request, the host's focus and visible items move onto a fold's card, the card presents its items (`aliases`)
 * and is activated as a synthetic card, and a fold's links stand for no item of the host's. The props pass through
 * unchanged when nothing folds.
 */
export function useMassFolds(props: GraphCanvasProps): GraphCanvasProps {
  // Folds stay open while the same document is shown, the Changes scope's views of it included.
  const document = props.scope?.all ?? props.source ?? props.model
  const folding = useFolding(props, document)
  const {drawnFor, folds} = folding
  const focus = useMemo(() => props.focus && {...props.focus, ids: new Set([...props.focus.ids].map(drawnFor))}, [props.focus, drawnFor])
  const visibleIds = useMemo(() => props.visibleIds && new Set([...props.visibleIds].map(drawnFor)), [props.visibleIds, drawnFor])
  if (!folds.size) return props
  const {synthetic, syntheticAction, aliases, prose} = props
  return {
    ...folding.props,
    source: document,
    ...(props.focus === undefined ? {} : {focus}),
    ...(visibleIds ? {visibleIds} : {}),
    // A fold's links stand for relationships the card presents: drawn, and opening the fold, but no item of the host's.
    synthetic: (id: string) => (isMassFold(id) && !folds.has(id)) || (synthetic?.(id) ?? false),
    syntheticAction: (entity: Entity) => {
      const fold = folds.get(entity.id)
      if (!fold) return syntheticAction?.(entity)
      return {label: fold.open ? fold.label : `Show ${fold.label}`, expanded: fold.open}
    },
    aliases: (id: string) => {
      const fold = folds.get(id)
      if (!fold) return aliases?.(id)
      if (fold.open) return undefined
      return [...fold.presents, ...fold.presents.flatMap(member => aliases?.(member) ?? [])]
    },
    prose: (entity: Entity) => folds.has(entity.id) || (prose?.(entity) ?? false),
  }
}
