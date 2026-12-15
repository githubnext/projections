import {fieldLines, statusParts} from '@githubnext/projections-renderer-kit'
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

function reason(row: Row, phrase: Phrase) {
  const {before, after} = row
  if (!before || !after) return undefined
  const fields = fieldLines(row).filter(line => !row.varied?.some(item => item.within && item.path === fieldPointer(line.key)))
  for (const {key} of fields) {
    const declared = phrase(after.kind, key)
    if (declared) return `Modified · ${declared}`
  }
  const signature = fields.find(({key}) => key === 'signature' || key === 'parameters')
  if (signature) return signature.key === 'signature' ? 'Signature changed' : 'Parameters changed'
  const implementation = fields.some(line => line.key === 'implementationDigest')
  if (implementation) {
    if (before.data?.implementationDigest === undefined || after.data?.implementationDigest === undefined) {
      return 'Implementation tracking changed'
    }
    return 'Implementation modified'
  }
  const field = fields[0]
  if (field?.key === 'icon') return 'Icon changed'
  if (field?.key === 'replicas') return 'Replicas changed'
  if (field?.key === 'folds') return 'Folds changed'
  if (field) return `Field ${fieldWords(field.key)} changed`
  if (before.label !== after.label) return 'Name changed'
  if (before.kind !== after.kind) return 'Kind changed'
  return undefined
}

export function comparisonOf(init: InitPayload) {
  return init.mode === 'comparison' ? init.comparison : undefined
}

/** Keep the comparator's status and any rename. A derived fact alone never promotes an unchanged row. */
export function architectureStatus(phrase: Phrase, comparison?: Comparison) {
  const recorded = recordedReasons(comparison)
  return (row: Row) => {
    if (row.status === 'unchanged') return undefined
    const authored = recorded.get(row.id)
    const mechanical = !authored && row.status === 'modified' ? reason(row, phrase) : undefined
    if (!authored && !mechanical) return undefined
    return statusParts(row).map(part => {
      if (part.status !== row.status) return part
      return {...part, label: mechanical ?? `${part.label} · ${authored}`, explainsChange: true}
    })
  }
}
