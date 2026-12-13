// The graph canvas's groups of identical changes in the Changes scope: the same change to items of one kind drawn as
// one card that counts them and opens in place (`foldIdenticalChanges`).
import {useCallback, useMemo} from 'react'
import {foldIdenticalChanges, type IdenticalFold} from '../../change-groups/fold.js'
import {identicalChangeGroups} from '../../change-groups/rule.js'
import {isIdenticalGroup} from '../../change-groups/model.js'
import {statusGlyphs, statusIcons, statusLabels, type StatusPart} from '../../emphasis.js'
import type {TransitionNode} from '../../graph-transition.js'
import {useKindNoun} from '../kind-nouns.js'
import {useFolds} from '../mass-folds.js'
import {useCanvasFolds} from './mass-folds.js'
import type {GraphCanvasProps} from './props.js'

/**
 * A group of relationships' status: their change, counted (`Added · 40`). Its card stands for the unchanged items at
 * the members' other ends, so the card itself is neutral (`holdsChanges`) and its status says what it holds.
 */
function heldStatus(fold: IdenticalFold, locale: string): StatusPart[] {
  const count = fold.group.changes.length.toLocaleString(locale)
  return [
    {
      status: fold.status,
      glyph: statusGlyphs[fold.status],
      icon: statusIcons[fold.status],
      label: `${statusLabels[fold.status]} · ${count}`,
    },
  ]
}

/**
 * The canvas's props with the Changes scope's groups of identical changes drawn as cards (`identicalChangeGroups`, or
 * the comparison's own `ComparisonModel.groups`, drawn by `foldIdenticalChanges`), unless `groupIdenticalChanges` is
 * `false`. Folded and opened as mass changes are (`useCanvasFolds`); a card standing for a group of relationships is
 * neutral, and its status counts the change it holds. The props pass through unchanged outside the Changes scope, in a
 * single extraction, and when nothing groups.
 */
export function useIdenticalGroups(props: GraphCanvasProps): GraphCanvasProps {
  const document = props.scope?.all ?? props.source ?? props.model
  const grouping = props.groupIdenticalChanges !== false && props.scope !== undefined && props.comparing
  const noun = useKindNoun()
  const {model, locale} = props
  // The groups depend on the model alone: opening or closing one draws them again without finding them again.
  const groups = useMemo(() => (grouping ? identicalChangeGroups(model) : undefined), [grouping, model])
  const fold = useCallback(
    (open: ReadonlySet<string>) => groups && foldIdenticalChanges(model, groups, {open, noun, locale}),
    [groups, model, noun, locale],
  )
  const folding = useFolds(props, document, fold)
  const drawn = useCanvasFolds(props, document, folding, isIdenticalGroup)
  const {folds} = folding
  if (!folds.size) return drawn
  const {holdsChanges, describeStatus} = props
  const held = (id: string) => folds.get(id)?.collection === 'relationships'
  return {
    ...drawn,
    holdsChanges: (id: string) => held(id) || (holdsChanges?.(id) ?? false),
    describeStatus: (node: TransitionNode) => {
      const group = folds.get(node.id)
      return group?.collection === 'relationships' ? heldStatus(group, locale) : describeStatus?.(node)
    },
  }
}
