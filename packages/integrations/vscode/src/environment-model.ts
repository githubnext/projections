// The environment and provenance, without VS Code, for tests: preparing a folder's environment through its backend
// (`POST /api/prepare`, then `GET /api/prepare/:id` until it finishes), the lines its output channel shows, the
// backend arguments a workspace strategy adds, and the provenance badge an extraction's run earns.
import {isCanceled} from './canceled.ts'
import type {Runner} from './runner.js'
import {noop} from './noop.ts'
import {msPerSecond, preparePollMs, statusAccepted, statusOk} from './constants.ts'

/** What `POST /api/prepare` and `GET /api/prepare/:id` return. */
export interface PrepareRun {
  id: string
  /** `cancelled` from a CLI before 0.16 (deprecations: runner-cancelled-status). */
  status: 'running' | 'succeeded' | 'failed' | 'canceled' | 'cancelled'
  revision?: string | null
  events: PrepareEvent[]
  error?: string
  report?: {target: string; root: string; strategy?: string; steps: {id: string; status: string; durationMs?: number}[]}
  /** The latest step's log, as it is now (its end). */
  log?: string
}

export interface PrepareEvent {
  step: string
  event: 'start' | 'skip' | 'succeeded' | 'failed'
  run?: string[]
  log?: string
  reason?: string
  error?: string
  durationMs?: number
}

/** One line for the prepare output channel. */
export function eventLine(event: PrepareEvent): string {
  switch (event.event) {
    case 'start':
      return `▶ ${event.step}: ${(event.run ?? []).join(' ')}${event.log ? ` (log: ${event.log})` : ''}`
    case 'skip':
      return `✓ ${event.step}: up to date (${event.reason ?? 'unchanged'})`
    case 'succeeded':
      return `✓ ${event.step}: done in ${((event.durationMs ?? 0) / msPerSecond).toFixed(1)} s`
    case 'failed':
      return `✗ ${event.step}: ${event.error ?? 'failed'}${event.log ? ` (log: ${event.log})` : ''}`
  }
  // An event a newer CLI reports: its step and name.
  return `${event.step}: ${String(event.event)}`
}

/**
 * Prepares the environment through a backend: starts the run, reports each new event's line, and returns the
 * finished run. Aborting `signal` cancels it in the backend.
 */
export async function prepareEnvironment(
  runner: Pick<Runner, 'request'>,
  options: {revision?: string; steps?: string[]; force?: boolean},
  report: (line: string) => void,
  signal?: AbortSignal,
  pollMs = preparePollMs,
): Promise<PrepareRun> {
  const body: Record<string, unknown> = {}
  if (options.revision) body.revision = options.revision
  if (options.steps?.length !== undefined && options.steps.length > 0) body.steps = options.steps
  if (options.force) body.force = true
  const started = await runner.request({method: 'POST', path: '/api/prepare', body})
  if (started.status !== statusAccepted) throw new Error(refusal(started.body) ?? `Preparing failed (${started.status})`)
  const id = (started.body as PrepareRun).id
  const cancel = () => void runner.request({method: 'POST', path: `/api/prepare/${id}/cancel`}).catch(noop)
  signal?.addEventListener('abort', cancel, {once: true})
  let shown = 0
  try {
    for (;;) {
      const response = await runner.request({method: 'GET', path: `/api/prepare/${id}`})
      if (response.status !== statusOk) throw new Error(refusal(response.body) ?? `Preparing failed (${response.status})`)
      const run = response.body as PrepareRun
      for (const event of run.events.slice(shown)) report(eventLine(event))
      shown = run.events.length
      if (run.status !== 'running') return isCanceled(run.status) ? {...run, status: 'canceled'} : run
      await new Promise(resolve => {
        setTimeout(resolve, pollMs)
      })
    }
  } finally {
    signal?.removeEventListener('abort', cancel)
  }
}

function refusal(body: unknown): string | undefined {
  const error = (body as {error?: unknown} | undefined)?.error
  if (typeof error === 'string') return error
  const message = (error as {message?: unknown} | null | undefined)?.message
  return typeof message === 'string' ? message : undefined
}

/** The backend arguments for the `projections.workspace` setting: `--workspace STRATEGY`, or none. */
export function workspaceArguments(setting: unknown): string[] {
  return typeof setting === 'string' && ['fresh', 'worktree', 'clone', 'sparse', 'none'].includes(setting) ? ['--workspace', setting] : []
}

/**
 * The backend arguments for the `projections.remote` and `projections.network` settings: `--remote=WHEN` when one is
 * chosen, and `--offline` when the network is off.
 */
export function networkArguments(remote: unknown, network: unknown): string[] {
  return [
    ...(typeof remote === 'string' && ['auto', 'on', 'off'].includes(remote) ? [`--remote=${remote}`] : []),
    ...(network === 'off' ? ['--offline'] : []),
  ]
}

/** How a download's day is said: "18 Dec", in UTC, as the host core's `networkSource` says it. */
const downloadDay = new Intl.DateTimeFormat('en-GB', {day: 'numeric', month: 'short', timeZone: 'UTC'})
/** A download's day in another year than now's: "18 Dec 2025". */
const downloadDayOfYear = new Intl.DateTimeFormat('en-GB', {day: 'numeric', month: 'short', year: 'numeric', timeZone: 'UTC'})

/**
 * When the CLI downloaded a CI extraction (`provenance.execution.fetched`), as every host says it: "downloaded just now",
 * or "downloaded 18 Dec, from the cache". The host core's `networkSource` uses the same words.
 */
export function downloadedWhen(fetched: unknown, now: Date = new Date()): string | undefined {
  const field = (key: string): unknown => (typeof fetched === 'object' && fetched !== null ? Reflect.get(fetched, key) : undefined)
  const at = field('at')
  if (typeof at !== 'string') return undefined
  if (field('now') === true) return 'downloaded just now'
  const day = new Date(at)
  if (Number.isNaN(day.getTime())) return undefined
  const format = day.getUTCFullYear() === now.getUTCFullYear() ? downloadDay : downloadDayOfYear
  return `downloaded ${format.format(day)}, from the cache`
}

/** The badge an extraction's run earns, from `provenance.execution`: who observed it, and how faithfully. */
export interface ProvenanceBadge {
  label: 'From CI' | 'Imported' | 'Local' | 'Approximate' | 'Stale' | 'Observed'
  detail: string
}

export function provenanceBadge(document: unknown): ProvenanceBadge | undefined {
  const execution = (document as {provenance?: {execution?: Record<string, unknown>}} | undefined)?.provenance?.execution
  if (!execution || typeof execution.source !== 'string') return undefined
  const at = typeof execution.at === 'string' ? ` at ${execution.at}` : ''
  const ci = execution.ci as {repository?: string; run?: number} | undefined
  const run = `CI run ${ci?.run ?? '?'} of ${ci?.repository ?? 'this repository'}`
  const fetched = downloadedWhen(execution.fetched)
  const downloaded = fetched ? `, ${fetched}` : ''
  // A side that came from the network says so whatever its fidelity.
  const cameFrom = execution.source === 'ci' && fetched ? ` It came from ${run}${downloaded}.` : ''
  if (execution.fidelity === 'stale') {
    return {label: 'Stale', detail: `The working tree changed while it was extracted; extract it again.${cameFrom}`}
  }
  if (execution.fidelity === 'approximate') {
    return {
      label: 'Approximate',
      detail: `Extracted with the working tree's dependencies, whose lockfiles differ from this revision's.${cameFrom}`,
    }
  }
  if (execution.source === 'ci') {
    // Only an authenticated artifact is official; an imported one only claims its run.
    return execution.official === true
      ? {label: 'From CI', detail: `The official extraction, published by ${run}${at}${downloaded}.`}
      : {label: 'Imported', detail: `Imported from an artifact that names ${run}${at}; unauthenticated, so not the official extraction.`}
  }
  if (execution.determinism === 'observed') return {label: 'Observed', detail: `An observation of varying data, made locally${at}.`}
  const where: Record<string, string> = {
    'local-in-place': 'in your checkout',
    'local-git-objects': "from Git's objects",
    'local-workspace': `in a ${typeof execution.strategy === 'string' ? execution.strategy : ''} workspace`,
    'local-materialized': 'in a temporary copy',
  }
  return {label: 'Local', detail: `Extracted on this machine ${where[execution.source] ?? ''}${at}.`.replaceAll(/\s+/gu, ' ')}
}
