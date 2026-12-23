// The extractor's warnings about a workflow (its findings), each identified so a comparison pairs them across revisions.
import type {ValueItem} from '@githubnext/projections-renderer-kit/react'
import {asText, record} from './facts.js'
import {dataOf} from './sections.js'
import type {WorkflowItem} from './model.js'

/** One of the extractor's warnings about a revision: its message (text with inline code) and what identifies it. */
export interface Warning {
  /**
   * The same in both revisions while the warning still applies: its kind and its message with each version in it
   * left out, so a warning whose message names another release (`Compiled by gh-aw v1.4.8`, was `v1.4.0`) is reworded,
   * not resolved and raised again. A kind can warn more than once (a field each import doesn't know), so the message
   * stays part of it.
   */
  key: string
  message: string
}

/** A version in a warning's message: `v1.4.8`, `1.3.0`, `2.0.0-rc.1`. */
const versionPattern = /\bv?\d+(?:\.\d+)+(?:-[0-9A-Za-z.-]+)?\b/gu

/** An entity's warnings (its findings with a message), each with its identity, the first of any that share one. */
export function warningsOf(entity: WorkflowItem['entity'] | undefined): Warning[] {
  const findings = dataOf(entity).findings
  const warnings = new Map<string, Warning>()
  for (const finding of (Array.isArray(findings) ? findings : []).map(record)) {
    if (typeof finding.message !== 'string') continue
    const key = `${asText(finding.kind ?? '')}:${finding.message.replaceAll(versionPattern, 'version')}`
    if (!warnings.has(key)) warnings.set(key, {key, message: finding.message})
  }
  return [...warnings.values()]
}

/** How a warning differs from the other revision's: new, still there (`was`, its message there, when reworded) or gone. */
export interface WarningChange extends Warning {
  change: 'added' | 'unchanged' | 'modified' | 'removed'
  was?: string
}

/**
 * The after revision's warnings, each new, unchanged or reworded against the before revision's, then the before
 * revision's that the change resolved. Without a before revision, each is as it is.
 */
export function warningChanges(before: WorkflowItem['entity'] | undefined, after: WorkflowItem['entity'] | undefined): WarningChange[] {
  const now = warningsOf(after)
  if (!before) return now.map(warning => ({...warning, change: 'unchanged'}))
  const old = new Map(warningsOf(before).map(warning => [warning.key, warning.message]))
  const kept = new Set(now.map(warning => warning.key))
  return [
    ...now.map((warning): WarningChange => {
      const was = old.get(warning.key)
      if (was === undefined) return {...warning, change: 'added'}
      if (was === warning.message) return {...warning, change: 'unchanged'}
      return {...warning, change: 'modified', was}
    }),
    ...[...old].filter(([key]) => !kept.has(key)).map(([key, message]): WarningChange => ({key, message, change: 'removed'})),
  ]
}

const reworded = (warning: WarningChange) => warning.change === 'modified'

/** A warning that changed, as an item of a list of changes; a reworded one's two messages make a word diff. */
const warningItem = ({key, message, change, was}: WarningChange): ValueItem => ({
  key: `warning:${key}`,
  label: `Warning: ${message}`,
  change,
  ...(was === undefined ? {} : {was: `Warning: ${was}`}),
})

/**
 * The warnings a change gained or resolved, as items of a list of changes, and those it reworded, as passages
 * (`ValueList layout="lines"`) that read as a word diff of their two messages.
 */
export function warningItems(before: WorkflowItem['entity'] | undefined, after: WorkflowItem['entity'] | undefined) {
  const changed = warningChanges(before, after).filter(warning => warning.change !== 'unchanged')
  return {listed: changed.filter(warning => !reworded(warning)).map(warningItem), reworded: changed.filter(reworded).map(warningItem)}
}
