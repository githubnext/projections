// A modified relationship's changes as field lines on the card it points to (see `GraphCanvasProps.changedRelationshipFields`).
import type {Entity, Relationship} from '@githubnext/projections-schemas'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import type {ComparisonModel} from '../model.js'
import type {FieldLine} from '../diff/lines.js'
import {relationshipLines} from '../diff/relationship-lines.js'

/**
 * Each card's lines for the modified relationships into it, by the card's row: what changed in each relationship
 * (`relationshipLines`, or `pick`'s lines), its key led by the card it comes from (`← checkout version`) and marked as
 * the relationship's (`FieldLine.of`). A relationship whose ends moved to other rows is drawn as its old and new routes
 * instead (an end renamed within its row hasn't moved), and one into a card the model doesn't draw has none.
 */
export function relationshipFieldLines(
  model: Pick<ComparisonModel, 'entities' | 'relationships' | 'entityRow'>,
  pick: (row: EntityChange<Relationship>) => readonly FieldLine[] | undefined = relationshipLines,
): Map<string, FieldLine[]> {
  const rows = new Map<string, EntityChange<Entity>>(model.entities.map(row => [row.id, row]))
  const lines = new Map<string, FieldLine[]>()
  for (const row of model.relationships) {
    const {before, after} = row
    if (row.status !== 'modified' || !before || !after) continue
    // Its ends as the model's rows: an end renamed to the same row (a declared rename) hasn't moved.
    const target = model.entityRow.after.get(after.to)
    const source = model.entityRow.after.get(after.from)
    if (model.entityRow.before.get(before.from) !== source || model.entityRow.before.get(before.to) !== target) continue
    if (target === undefined || !rows.has(target)) continue
    const found = pick(row)
    if (found === undefined || found.length === 0) continue
    const from = source === undefined ? after.from : (rows.get(source)?.after?.label ?? after.from)
    const own = lines.get(target) ?? []
    for (const line of found) own.push({...line, key: `← ${from} ${line.key}`, of: [row.id]})
    lines.set(target, own)
  }
  return lines
}
