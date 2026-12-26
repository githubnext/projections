// What changed that no other row of a workflow card shows, by path: the card's "Also changed" row.
import {codeSpan} from '@githubnext/projections-schemas'
import {formatValue, leafChanges} from '@githubnext/projections-renderer-kit'

import type {Value} from './sections.js'

type Data = Record<string, unknown>

/** A value as inline code, as the kit writes a changed value (`formatValue`): never JSON. */
const code = (value: unknown) => codeSpan(formatValue(value))

/**
 * The data a card shows, by path: a change anywhere else (the concurrency group, gh-aw's settings for the GitHub tool,
 * the safe outputs' allowed domains, a description) is listed under "Also changed", so a workflow is never marked
 * modified with nothing visibly changed.
 */
const shownPaths = [
  'path',
  'name',
  'triggers',
  'activation.roles',
  'activation.rolesDeclared',
  'tools',
  'github.toolsets',
  'github.repos',
  'github.settings.minIntegrity',
  'github.settings.readOnly',
  'github.settings.lockdown',
  'sources',
  'mcpServers',
  'bash',
  'network.allowed',
  'network.blocked',
  'permissions',
  'safeOutputs.handlers',
  'safeOutputs.jobs',
  'safeOutputs.staged',
  'safeOutputs.sources',
  'limits',
  'custom',
  'skills',
  'secrets',
  'engine.id',
  'engine.model',
  'strict',
  'lock.status',
  'deprecated',
  'unrecognized',
]
/**
 * Paths drawn in part: Loads shows an import by its path, whether it was read and its classes (an import that arrives or
 * leaves changes the whole list), and the card's warnings are the findings, worded from their facts, which the diff
 * lists for both revisions.
 */
const shownPatterns = [/^imports$/u, /^imports\[\d+\]\.(?:path|found|classes)(?:[.[]|$)/u, /^findings(?:$|\[)/u]
const shown = (path: string) =>
  shownPaths.some(prefix => path === prefix || path.startsWith(`${prefix}.`) || path.startsWith(`${prefix}[`)) ||
  shownPatterns.some(pattern => pattern.test(path))

/** Whatever else changed between this revision's data and the other's, each path with its value here. */
export function otherChanges(data: Data, theirs?: Data): Value[] {
  if (!theirs) return []
  return leafChanges(theirs, data, '')
    .filter(change => !shown(change.key) && change.after !== undefined)
    .map(change => ({
      key: `other:${change.key}`,
      text: `${codeSpan(change.key)} ${code(change.after)}`,
      name: change.key,
      value: formatValue(change.after),
    }))
}
