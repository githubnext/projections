import {diffCardSpacing, fieldLines, statusParts} from '@githubnext/projections-renderer-kit'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import type {Comparison, Entity} from '@githubnext/projections-schemas'
import type {InitPayload} from '@githubnext/projections-renderer-sdk/protocol'
import {fieldWords} from '../facts/changes.js'
import {fieldPointer} from '../facts/fields.js'
import {recordedReasons} from './recorded-reasons.js'

type Row = EntityChange<Entity>
type Phrase = (kind: string, field: string) => string | undefined

/**
 * A mechanical reason: its words, and whether a diff card's body already shows what it names (the field it names is
 * among those the body lists, see `diffCardSpacing.fieldLineLimit`; a changed implementation and a kind never are).
 */
interface Reason {
  text: string
  shown: boolean
}

function reason(row: Row, phrase: Phrase): Reason | undefined {
  const {before, after} = row
  if (!before || !after) return undefined
  const fields = fieldLines(row).filter(line => !row.varied?.some(item => item.within && item.path === fieldPointer(line.key)))
  // The definition's own words for a field's change are kept, as a comparator's are.
  for (const {key} of fields) {
    const declared = phrase(after.kind, key)
    if (declared) return {text: `Modified · ${declared}`, shown: false}
  }
  const listed = new Set(
    fields
      .filter(line => line.key !== 'implementationDigest')
      .slice(0, diffCardSpacing.fieldLineLimit)
      .map(line => line.key),
  )
  const said = (text: string, key?: string): Reason => ({text, shown: key === undefined || listed.has(key)})
  const signature = fields.find(({key}) => key === 'signature' || key === 'parameters')
  if (signature) return said(signature.key === 'signature' ? 'Signature changed' : 'Parameters changed', signature.key)
  const implementation = fields.some(line => line.key === 'implementationDigest')
  if (implementation) {
    if (before.data?.implementationDigest === undefined || after.data?.implementationDigest === undefined) {
      return said('Implementation tracking changed', 'implementationDigest')
    }
    return said('Code changed', 'implementationDigest')
  }
  const field = fields[0]
  if (field?.key === 'icon') return said('Icon changed', 'icon')
  if (field?.key === 'replicas') return said('Replicas changed', 'replicas')
  if (field?.key === 'folds') return said('Folds changed', 'folds')
  if (field) return said(`Field ${fieldWords(field.key)} changed`, field.key)
  if (before.label !== after.label) return said('Name changed')
  if (before.kind !== after.kind) return said('Kind changed', 'kind')
  return undefined
}

export function comparisonOf(init: InitPayload) {
  return init.mode === 'comparison' ? init.comparison : undefined
}

/**
 * Keep the comparator's status and any rename. A derived fact alone never promotes an unchanged row. A modified card's
 * status explains its change: in the comparator's words, the definition's, or a mechanical reason. In the diff (`diff`),
 * where a modified card's body lists its changed fields, a mechanical reason naming one it lists is left out, so the
 * status says only `Modified` rather than repeating the body.
 */
export function architectureStatus(phrase: Phrase, comparison?: Comparison, diff = false) {
  const recorded = recordedReasons(comparison)
  return (row: Row) => {
    if (row.status === 'unchanged') return undefined
    const authored = recorded(row)
    const found = !authored && row.status === 'modified' ? reason(row, phrase) : undefined
    const mechanical = found && !(diff && found.shown) ? found.text : undefined
    if (!authored && !mechanical) return undefined
    return statusParts(row).map(part => {
      if (part.status !== row.status) return part
      return {...part, label: mechanical ?? `${part.label} · ${authored}`, explainsChange: true}
    })
  }
}
