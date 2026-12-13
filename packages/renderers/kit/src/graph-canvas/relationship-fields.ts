// A modified relationship's changes as field lines on the card it points to (see `GraphCanvasProps.changedRelationshipFields`).
import type {Entity, Relationship} from '@githubnext/projections-schemas'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import type {ComparisonModel} from '../model.js'
import type {FieldLine} from '../diff/lines.js'
import {relationshipLines} from '../diff/relationship-lines.js'

/**
 * A relationship's data field named by a line's key (`relationshipLines`): the key, or after `data.` for one named like
 * the relationship's own label or kind; `undefined` for its own label and kind, which aren't data fields.
 */
function dataField(key: string): string | undefined {
  if (key.startsWith('data.')) return key.slice('data.'.length)
  return key === 'label' || key === 'kind' ? undefined : key
}

/**
 * Each card's lines for the modified relationships into it, by the card's row: what changed in each relationship
 * (`relationshipLines`, or `pick`'s lines), marked as the relationship's (`FieldLine.of`) and led by the card it comes
 * from. A field whose relationship kind declares a phrase for it (`phrase`, the definition's
 * `presentation.kinds.<kind>.fields.<field>.phrase`) reads as that card, the phrase and the change on one line
 * (`@acme/web requires ^5.1.0 → ^5.2.0`, `FieldLine.phrase`); any other keeps its name after the card it comes from
 * (`← checkout version`). A relationship whose ends moved to other rows is drawn as its old and new routes instead (an
 * end renamed within its row hasn't moved), and one into a card the model doesn't draw has none.
 */
export function relationshipFieldLines(
  model: Pick<ComparisonModel, 'entities' | 'relationships' | 'entityRow'>,
  pick: (row: EntityChange<Relationship>) => readonly FieldLine[] | undefined = relationshipLines,
  phrase: (kind: string, field: string) => string | undefined = () => undefined,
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
    for (const line of found) {
      const field = dataField(line.key)
      const declared = field === undefined ? undefined : phrase(after.kind, field)
      own.push(
        declared === undefined
          ? {...line, key: `← ${from} ${line.key}`, of: [row.id]}
          : {...line, key: from, phrase: declared, of: [row.id]},
      )
    }
    lines.set(target, own)
  }
  return lines
}
