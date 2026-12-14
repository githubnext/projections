import {bandChanges, fieldLines, statusParts, type CardBand, type CardBandRow} from '@githubnext/projections-renderer-kit'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import type {Entity} from '@githubnext/projections-schemas'
import {fieldWords} from '../facts/changes.js'
import {fieldPointer} from '../facts/fields.js'

type Row = EntityChange<Entity>
type Phrase = (kind: string, field: string) => string | undefined

/** A change to what this component touches, not necessarily to the component itself. */
export function factReason(before: readonly CardBandRow[], after: readonly CardBandRow[]) {
  const flags = bandChanges(before, after, 'Flags')
  const systems = bandChanges(before, after, 'Reaches')
  const entries = bandChanges(before, after, 'Runs in')
  if (flags.length > 1) return 'flags changed'
  if (flags.length) return flags[0]?.mark === 'added' ? 'flag added' : 'flag removed'
  if (systems.length > 1) return 'reach changed'
  const system = systems[0]
  if (system) return system.mark === 'added' ? `now reaches ${system.name}` : `no longer reaches ${system.name}`
  if (entries.length > 1) return 'entry points changed'
  if (entries.length) return entries[0]?.mark === 'added' ? 'new entry point' : 'entry point removed'
  return undefined
}

function reason(row: Row, band: CardBand | undefined, phrase: Phrase) {
  const {before, after} = row
  if (!before || !after) return undefined
  const fields = fieldLines(row).filter(line => !row.varied?.some(item => item.within && item.path === fieldPointer(line.key)))
  for (const {key} of fields) {
    const declared = phrase(after.kind, key)
    if (declared) return declared
  }
  const signature = fields.find(({key}) => key === 'signature' || key === 'parameters')
  if (signature) return `${signature.key} changed`
  const derived = band && factReason(band(before), band(after))
  if (derived) return derived
  const implementation = fields.some(line => line.key === 'implementationDigest')
  if (implementation) {
    if (before.data?.implementationDigest === undefined || after.data?.implementationDigest === undefined) {
      return 'implementation tracking changed'
    }
    return 'implementation'
  }
  const field = fields[0]
  if (field) return `${fieldWords(field.key)} changed`
  if (before.label !== after.label) return 'name changed'
  if (before.kind !== after.kind) return 'kind changed'
  return undefined
}

/** Keep the comparator's status and any rename. A derived fact alone never promotes an unchanged row. */
export function architectureStatus(band: CardBand | undefined, phrase: Phrase) {
  return (row: Row) => {
    if (row.status !== 'modified') return undefined
    const why = reason(row, band, phrase)
    if (!why) return undefined
    const label = `Modified · ${why}`
    return statusParts(row).map(part => (part.status === 'modified' ? {...part, label, explainsChange: true} : part))
  }
}
