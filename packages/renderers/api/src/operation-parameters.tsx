import {useMemo, useState} from 'react'
import type {Entity} from '@githubnext/projections-schemas'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import {isAnnounced, isChanged, isDrawn, type ChangesScope, type ComparisonModel} from '@githubnext/projections-renderer-kit'
import {ChangeFooter, Prose, useDrawnItem, useSelectControl} from '@githubnext/projections-renderer-kit/react'
import {operationParameters, type SectionId} from './sections.js'
import {Attributes} from './attributes-view.js'
import {DataChanges} from './data-changes-view.js'
import {DiffSignature, RevisionSignature} from './signature-view.js'
import type {Side} from './signature.js'
import {reasonText, type Compatibility} from './compatibility.js'
import {CompatibilityFooter} from './compatibility-view.js'
import {sharedRoutePrefix} from './routes.js'

/** The shared route prefix excludes parameters, in the revision whose routes are shown. */
export function operationRoutePrefix(model: ComparisonModel, sections: ReadonlyMap<string, SectionId>, side: Side): string | undefined {
  const owners = operationParameters(model, side)
  return sharedRoutePrefix(
    model[side].entities.filter(entity => sections.get(entity.id) === 'routes' && !owners.has(model.entityRow[side].get(entity.id) ?? '')),
  )
}

/** A breaking parameter keeps its containing operation in the breaking-only view. */
export function hasBreakingParameter(
  row: EntityChange<Entity>,
  parameters: ReadonlyMap<string, EntityChange<Entity>[]>,
  compatibility: Compatibility | undefined,
): boolean {
  return (
    compatibility?.changes.get(row.id)?.level === 'breaking' ||
    Boolean(parameters.get(row.id)?.some(child => compatibility?.changes.get(child.id)?.level === 'breaking'))
  )
}

/** Place parameter changes under their containing operation, including when a scope selects only the parameter. */
export function useOperationParameters(model: ComparisonModel, side: Side | undefined, scope: ChangesScope | undefined) {
  const owners = useMemo(() => operationParameters(model, side), [model, side])
  const parameters = useMemo(() => {
    const byOwner = new Map<string, EntityChange<Entity>[]>()
    for (const row of model.entities) {
      const owner = owners.get(row.id)
      if (!owner) continue
      const children = byOwner.get(owner) ?? []
      children.push(row)
      byOwner.set(owner, children)
    }
    return byOwner
  }, [model, owners])
  const effectiveScope = useMemo(() => {
    if (!scope) return undefined
    const shown = new Set(scope.shown)
    const changes = new Set(scope.changes)
    for (const [child, owner] of owners) {
      if (shown.has(child)) shown.add(owner)
      if (changes.has(child)) changes.add(owner)
    }
    return {...scope, shown, changes}
  }, [scope, owners])
  const capChanges = useMemo(() => {
    const changes = new Set(effectiveScope?.changes ?? model.entities.filter(isChanged).map(row => row.id))
    for (const [child, owner] of owners) if (changes.has(child)) changes.add(owner)
    return changes
  }, [effectiveScope, model, owners])
  return {owners, parameters, effectiveScope, capChanges}
}

/** Operation parameters keep their own signatures and constraints without becoming route rows. */
export function OperationParameters({
  rows,
  side,
  diff,
  comparing,
  emphasis,
  ownerChanged,
  compatibility,
  onSelect,
  selectedId,
}: {
  rows: EntityChange<Entity>[]
  side: Side
  diff: boolean
  comparing: boolean
  emphasis: (row: EntityChange<Entity>) => number
  ownerChanged: boolean
  compatibility: Compatibility | undefined
  onSelect: (id: string) => void
  selectedId: string | null
}) {
  const changed = rows.filter(isChanged)
  const hasSelection = rows.some(row => row.id === selectedId)
  const initialOpen =
    changed.some(row => row.before && row.after) ||
    (!ownerChanged && changed.length > 0) ||
    changed.some(row => compatibility?.changes.has(row.id)) ||
    hasSelection
  const [state, setState] = useState({selection: selectedId, open: initialOpen})
  const open = state.selection !== selectedId && hasSelection ? true : state.open
  if (!rows.length) return null
  return (
    <details
      className="api-operation-parameters"
      open={open}
      onToggle={event => setState({selection: selectedId, open: event.currentTarget.open})}
    >
      <summary>Parameters{changed.length > 0 ? ` (${changed.length} changed)` : ''}</summary>
      {open &&
        rows.map(row => (
          <OperationParameter
            key={row.id}
            row={row}
            side={side}
            diff={diff}
            comparing={comparing}
            emphasis={emphasis(row)}
            selected={selectedId === row.id}
            onSelect={onSelect}
            compatibility={compatibility}
          />
        ))}
    </details>
  )
}

function OperationParameter({
  row,
  side,
  diff,
  comparing,
  emphasis,
  selected,
  onSelect,
  compatibility,
}: {
  row: EntityChange<Entity>
  side: Side
  diff: boolean
  comparing: boolean
  emphasis: number
  selected: boolean
  onSelect: (id: string) => void
  compatibility: Compatibility | undefined
}) {
  const select = useSelectControl()
  useDrawnItem(isChanged(row))
  const classified = compatibility?.changes.get(row.id)
  return (
    <div className="api-operation-parameter" data-entity-id={row.id}>
      <button type="button" className="entity-link" {...select(selected)} onClick={() => onSelect(row.id)}>
        {(diff ? (row.after ?? row.before) : row[side])?.label}
      </button>
      {diff ? <DiffSignature row={row} /> : <RevisionSignature row={row} side={side} emphasized={emphasis > 0} />}
      <Attributes row={row} side={diff ? undefined : side} emphasized={emphasis > 0} />
      {diff && <DataChanges row={row} emphasis={emphasis} />}
      {diff && classified && (
        <p
          className="api-compatibility-reason"
          data-compatibility={classified.level}
          style={{visibility: isDrawn(emphasis) ? 'visible' : 'hidden', opacity: Math.min(1, emphasis)}}
          aria-hidden={!isAnnounced(emphasis)}
        >
          <Prose>{reasonText(classified)}</Prose>
        </p>
      )}
      {comparing &&
        (compatibility ? (
          <CompatibilityFooter row={row} emphasis={emphasis} classified={classified} diff={diff} />
        ) : (
          <ChangeFooter className="api-declaration-footer" change={row} emphasis={emphasis} />
        ))}
    </div>
  )
}
