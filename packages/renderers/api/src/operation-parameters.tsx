import {useMemo} from 'react'
import type {Entity} from '@githubnext/projections-schemas'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import {isChanged, type ChangesScope, type ComparisonModel} from '@githubnext/projections-renderer-kit'
import {operationParameters, type SectionId} from './sections.js'
import {Attributes} from './attributes-view.js'
import {DataChanges} from './data-changes-view.js'
import {DiffSignature, RevisionSignature} from './signature-view.js'
import type {Side} from './signature.js'
import type {Compatibility} from './compatibility.js'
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
  emphasis,
  ownerChanged,
  onSelect,
  selectedId,
}: {
  rows: EntityChange<Entity>[]
  side: Side
  diff: boolean
  emphasis: (row: EntityChange<Entity>) => number
  ownerChanged: boolean
  onSelect: (id: string) => void
  selectedId: string | null
}) {
  if (!rows.length) return null
  const changed = rows.filter(isChanged)
  const open = changed.some(row => row.before && row.after) || (!ownerChanged && changed.length > 0)
  return (
    <details className="api-operation-parameters" open={open}>
      <summary>Parameters{changed.length > 0 ? ` (${changed.length} changed)` : ''}</summary>
      {rows.map(row => (
        <div className="api-operation-parameter" key={row.id}>
          <button type="button" className="entity-link" aria-pressed={selectedId === row.id} onClick={() => onSelect(row.id)}>
            {(diff ? (row.after ?? row.before) : row[side])?.label}
          </button>
          {diff ? <DiffSignature row={row} /> : <RevisionSignature row={row} side={side} emphasized={emphasis(row) > 0} />}
          <Attributes row={row} side={diff ? undefined : side} emphasized={emphasis(row) > 0} />
          {diff && <DataChanges row={row} emphasis={emphasis(row)} />}
        </div>
      ))}
    </details>
  )
}
