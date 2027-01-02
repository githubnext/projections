// The message catalogs gate: every owner's catalogs against its English, message by message (decision 0222,
// tools/scripts/check-message-catalogs.mjs). It reads the kit's and host core's words from their build, and parses
// MessageFormat 2 with the renderer SDK's, so with --fast, which builds nothing, it waits until those are current.
import {spawnSync} from 'node:child_process'
import {messageCatalogsOutputBytes, namedFallbacks} from '../constants.ts'
import {buildStatus} from './builds.ts'
import type {Findings, Gate, GateContext, Plan} from './gates.ts'
import {isRecord} from './guards.ts'
import {TOOLS} from './invocation.ts'
import type {Problem} from './problems.ts'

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
    // A deleted catalog counts too: scoped checks list what a change deletes apart from what it changes.
    ![...(context.files ?? []), ...(context.deleted ?? [])].some(path => touchesCatalogs.test(path))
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
    return {internal: () => findings(context.root)}
  }
}

/** One owner's report, as check-message-catalogs.mjs --json prints it. */
interface Report {
  owner: string
  messages: number
  locales: {locale: string; file: string; translated: number; fallbacks: string[]}[]
}

/** What check-message-catalogs.mjs --json prints: its errors and each owner's report. */
interface Output {
  errors: {file: string; line?: number; message: string}[]
  reports: Report[]
}

/** Whether `value` has the shape of the check's `--json` output. */
function isOutput(value: unknown): value is Output {
  return isRecord(value) && Array.isArray(value.errors) && Array.isArray(value.reports)
}

/** Runs `args` with node in `root`: its exit status and what it printed. */
function node(root: string, args: string[]): {status: number | null; output: string} {
  const ran = spawnSync(process.execPath, args, {cwd: root, encoding: 'utf8', maxBuffer: messageCatalogsOutputBytes})
  return {status: ran.status, output: `${ran.stdout}${ran.stderr}`}
}

/** One locale's fallbacks as a warning: a gap isn't an error, but tools check says what falls back to English. */
function fallbackWarning(report: Report, locale: Report['locales'][number]): Problem {
  const named = locale.fallbacks.slice(0, namedFallbacks).join(', ')
  const rest = locale.fallbacks.length - namedFallbacks
  const more = rest > 0 ? ` and ${rest} more` : ''
  return {
    file: locale.file,
    line: undefined,
    message: `${report.owner} ${locale.locale}: ${locale.translated} of ${report.messages} translated; falls back to English: ${named}${more}`,
  }
}

/** The check's own tests, then the check: its errors as problems, and what falls back to English as warnings. */
function findings(root: string): Findings {
  const tests = node(root, ['--test', 'tools/scripts/check-message-catalogs.test.mjs'])
  if (tests.status !== 0) {
    return [{file: 'tools/scripts/check-message-catalogs.test.mjs', line: undefined, message: `its tests fail:\n${tests.output.trim()}`}]
  }
  const checked = node(root, ['tools/scripts/check-message-catalogs.mjs', '--json'])
  let parsed: unknown
  try {
    parsed = JSON.parse(checked.output)
  } catch {
    parsed = undefined
  }
  if (!isOutput(parsed)) {
    return [{file: 'tools/scripts/check-message-catalogs.mjs', line: undefined, message: checked.output.trim() || 'printed nothing'}]
  }
  const problems = parsed.errors.map(({file, line, message}) => ({file, line, message}))
  const warnings = parsed.reports.flatMap(report =>
    report.locales.filter(locale => locale.fallbacks.length).map(locale => fallbackWarning(report, locale)),
  )
  return {problems, warnings}
}

export const messageCatalogsGate: Gate = {
  name: 'message-catalogs',
  fast: true,
  description:
    "Every owner's message catalogs (the kit's, host core's and the producers' messages/*.json) against its English: MessageFormat 2 that parses, no ID its English lacks, a translation's arguments its English's and a noun with its other form; reports what falls back to English (npm run check:message-catalogs)",
  after: ['build'],
  plan,
}
