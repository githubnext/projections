// Lines of field changes without those showing presentation fields (`presentationFields`), whose differences are never
// a change (see `GraphCanvasProps.changedFields` and `changedRelationshipFields`).
import {presentationFields, type Entity} from '@githubnext/projections-schemas'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import type {ComparisonModel} from '../model.js'
import type {FieldLine} from '../diff/lines.js'
import {repeatedLabel} from '../diff/relationship-lines.js'

/**
 * A relationship's data field named by a line's key (`relationshipLines`): the key, or `label` and `kind` after `data.`
 * (a data field named like the relationship's own label or kind, `data.kind`); `undefined` for its own label and kind,
 * which aren't data fields. Any other key is a data field's name as written, `data.version` included.
 */
function dataField(key: string): string | undefined {
  if (key === 'data.label' || key === 'data.kind') return key.slice('data.'.length)
  return key === 'label' || key === 'kind' ? undefined : key
}

/**
 * The relationship data field a line shows: the one it names (`FieldLine.dataField`, as `relationshipLines` names it),
 * else the field a summary line names (`FieldLine.field`), else the one its key names (`dataField`).
 */
export function lineField(line: FieldLine): string | undefined {
  if (line.dataField !== undefined) return line.dataField
  if (line.summary && line.field !== undefined) return line.field
  return dataField(line.key)
}

/** `lines` without those showing one of the `presentation` fields (`lineField`), whose differences are never a change. */
function withoutPresentation(lines: readonly FieldLine[], presentation: ReadonlySet<string> | undefined): FieldLine[] {
  return lines.filter(line => {
    const field = lineField(line)
    return field === undefined || !presentation?.has(field)
  })
}

/**
 * A picker's lines for a relationship without its presentation fields (`skipped`). Where one it left out is a line of
 * `relationshipLines` that repeated the relationship's label change, which it then left out (`repeatedLabel`), the
 * label's line comes back unless another line still says that change: a picker that doesn't pass `presentation` on to
 * `relationshipLines` hides no change.
 */
export function picked(
  lines: readonly FieldLine[] | undefined,
  skipped: ReadonlySet<string> | undefined,
): readonly FieldLine[] | undefined {
  if (lines === undefined) return undefined
  const kept = withoutPresentation(lines, skipped)
  const label = lines
    .filter(line => !kept.includes(line))
    .map(repeatedLabel)
    .find(line => line !== undefined)
  if (!label || kept.some(line => line.before === label.before && line.after === label.after)) return kept
  return [label, ...kept]
}

/**
 * Each modified entity row's field changes (`pick`, as `GraphCanvasProps.changedFields`), by its row ID: asked with the
 * row's presentation fields (`presentationFields`), and without lines showing one, whose differences are never a change,
 * for a picker that doesn't pass them on.
 */
export function entityFieldLines(
  model: Pick<ComparisonModel, 'entities'> & Partial<Pick<ComparisonModel, 'before' | 'after'>>,
  pick: ((row: EntityChange<Entity>, context: {presentation?: ReadonlySet<string>}) => readonly FieldLine[] | undefined) | undefined,
): Map<string, readonly FieldLine[]> {
  const lines = new Map<string, readonly FieldLine[]>()
  if (!pick) return lines
  const presentation = model.before && model.after ? presentationFields({before: model.before, after: model.after}) : undefined
  for (const row of model.entities) {
    if (row.status !== 'modified') continue
    const skipped = presentation?.of('entities', row.before, row.after)
    const found = pick(row, skipped?.size ? {presentation: skipped} : {})
    const shown = found && withoutPresentation(found, skipped)
    if (shown !== undefined && shown.length > 0) lines.set(row.id, shown)
  }
  return lines
}
