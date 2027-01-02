// The message catalogs gate: every owner's catalogs against its English, message by message (decision 0222,
// tools/scripts/check-message-catalogs.mjs). It reads the kit's and host core's words from their build, and parses
// MessageFormat 2 with the renderer SDK's, so with --fast, which builds nothing, it waits until those are current.
import {buildStatus} from './builds.ts'
import type {Gate, GateContext, Plan} from './gates.ts'
import {TOOLS} from './invocation.ts'
import {npm} from './typed-gates.ts'

/** The workspaces whose build the check reads. */
const readsBuilt = ['packages/renderers/sdk', 'packages/renderers/kit', 'packages/host/core']

/** Changed files outside those workspaces that can change what the check finds: a producer's catalog, or the check. */
const touchesCatalogs =
  /^packages\/.+\/messages\/[^/]+\.json$|^tools\/scripts\/(?:check-)?message-catalogs|^tools\/cli\/src\/lib\/message-catalogs-gate\.ts$/u

/** The workspaces the check reads whose build isn't current, each with why. */
function outdated(context: GateContext): {path: string; reason: string}[] {
  return readsBuilt.flatMap(path => {
    const unit = context.units.find(entry => entry.path === path)
    const status = unit && buildStatus(context.root, unit)
    return status && status.state !== 'current' ? [{path, reason: status.reason}] : []
  })
}

function plan(context: GateContext): Plan {
  const affected = context.affected
  if (
    affected &&
    !readsBuilt.some(path => affected.changed.includes(path)) &&
    !(context.files ?? []).some(path => touchesCatalogs.test(path))
  ) {
    return {skip: 'no message catalog or what reads one changed'}
  }
  const waiting = context.fast ? outdated(context) : []
  if (waiting.length) {
    return {
      skip: `not checked until ${TOOLS} build ${waiting.map(entry => entry.path).join(' ')}: ${waiting.map(entry => `${entry.path} (${entry.reason})`).join('; ')}`,
      waitingFor: waiting.map(entry => entry.path),
    }
  } else {
    return {commands: [npm('run', '--silent', 'check:message-catalogs')]}
  }
}

export const messageCatalogsGate: Gate = {
  name: 'message-catalogs',
  fast: true,
  description:
    "Every owner's message catalogs (the kit's, host core's and the producers' messages/*.json) against its English: MessageFormat 2 that parses, no ID its English lacks, a translation's arguments its English's and a noun with its other form; reports what falls back to English (npm run check:message-catalogs)",
  after: ['build'],
  plan,
}
