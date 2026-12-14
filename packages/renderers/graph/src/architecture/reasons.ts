import {bandChanges, fieldLines, statusParts, type CardBand, type CardBandRow} from '@githubnext/projections-renderer-kit'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import type {Comparison, Entity} from '@githubnext/projections-schemas'
import type {InitPayload} from '@githubnext/projections-renderer-sdk/protocol'
import {fieldWords} from '../facts/changes.js'
import {fieldPointer} from '../facts/fields.js'

type Row = EntityChange<Entity>
type Phrase = (kind: string, field: string) => string | undefined

function record(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

function verdict(value: unknown) {
  const items: readonly unknown[] = Array.isArray(value) ? value : [value]
  for (const item of items) {
    const text = record(item) ? (item.verdict ?? item.name) : item
    if (typeof text === 'string' && text.trim()) return text.trim()
  }
  return undefined
}

/** Annotations are local to a rules comparator unless it publishes them in metadata. */
function recordedReasons(comparison: Comparison | undefined) {
  const reasons = new Map<string, string>()
  if (!comparison) return reasons
  const metadata: Record<string, unknown> = comparison.metadata ?? {}
  const tables = [metadata, ...Object.values(metadata).filter(record)].flatMap(namespace =>
    [namespace.interpretations, namespace.annotations].filter(record),
  )
  for (const change of comparison.changes) {
    if (change.collection !== 'entities' || change.status === 'unchanged') continue
    for (const table of tables) {
      if (!Object.hasOwn(table, change.id)) continue
      const text = verdict(table[change.id])
      if (text) {
        reasons.set(change.id, text)
        break
      }
    }
    if (!reasons.has(change.id) && change.summary?.trim()) reasons.set(change.id, change.summary.trim())
  }
  return reasons
}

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

export function comparisonOf(init: InitPayload) {
  return init.mode === 'comparison' ? init.comparison : undefined
}

/** Keep the comparator's status and any rename. A derived fact alone never promotes an unchanged row. */
export function architectureStatus(band: CardBand | undefined, phrase: Phrase, comparison?: Comparison) {
  const recorded = recordedReasons(comparison)
  return (row: Row) => {
    if (row.status === 'unchanged') return undefined
    const why = recorded.get(row.id) ?? (row.status === 'modified' ? reason(row, band, phrase) : undefined)
    if (!why) return undefined
    return statusParts(row).map(part =>
      part.status === row.status ? {...part, label: `${part.label} · ${why}`, explainsChange: true} : part,
    )
  }
}
