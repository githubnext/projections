import {decodeRunnerResponse} from '@githubnext/projections-schemas/runner'
import {jobPollMs, statusAccepted, statusOk} from '../constants.ts'
import type {Lease} from '../backends.js'
import {workspaceChanges} from '../bridge/responses.ts'
import {jobChangeCount, type RevisionPair} from '../projections/pairs.ts'
import {parseDefinitions, type DefinitionList} from '../projections/definitions.ts'
import {noop} from '../noop.ts'

type Runner = Awaited<ReturnType<Lease['current']>>

/** A refusal's diagnostics as sentences, never its raw body. */
export function readable(status: number, body: unknown): string {
  const diagnostics = (body as {diagnostics?: ({message?: unknown} | null)[]} | null)?.diagnostics
  const messages = Array.isArray(diagnostics) ? diagnostics.flatMap(item => (typeof item?.message === 'string' ? [item.message] : [])) : []
  return messages.length ? messages.join('; ') : `The Projections backend refused the request (${status})`
}

/** A request that got no answer, and why. */
interface Unreachable {
  unreachable: string
}

const unreachable = (error: unknown): Unreachable => ({unreachable: error instanceof Error ? error.message : String(error)})

/** The folder's backend's answers: its definitions (the working tree's and `HEAD`'s), candidates, pairs and generation. */
export async function fetchFolder(runner: Runner, known: number) {
  const [definitions, committed, explore, pairs, changes] = await Promise.all([
    runner.request({method: 'GET', path: '/api/definitions?ref=working-tree'}),
    // The committed definitions, which tabs apply (D4): their titles name the rows and tabs.
    runner.request({method: 'GET', path: '/api/definitions?ref=HEAD'}).catch((error: unknown) => unreachable(error)),
    runner.request({method: 'GET', path: '/api/explore'}),
    runner.request({method: 'GET', path: '/api/pairs'}),
    // The current generation, which `since=0` answers at once.
    known ? undefined : runner.request({method: 'GET', path: '/api/changes?since=0'}).catch(() => undefined),
  ])
  return {definitions, committed, explore, pairs, generation: workspaceChanges(changes?.body)?.generation}
}

/**
 * `HEAD`'s definitions: `read`; `absent` when the repository has no commits yet, so there are none; or `failed`, with
 * why, when it has commits but they couldn't be read. A failure isn't the same as no commits.
 */
export type CommittedDefinitions = {state: 'read'; definitions: DefinitionList} | {state: 'absent'} | {state: 'failed'; reason: string}

/** `HEAD`'s definitions from the backend's answer; `hasCommits` is whether the repository has a `HEAD` commit. */
export function committedDefinitions(response: {status: number; body: unknown} | Unreachable, hasCommits: boolean): CommittedDefinitions {
  if ('unreachable' in response) return {state: 'failed', reason: `HEAD's definitions couldn't be requested: ${response.unreachable}`}
  if (response.status !== statusOk) {
    return hasCommits ? {state: 'failed', reason: readable(response.status, response.body)} : {state: 'absent'}
  }
  try {
    return {state: 'read', definitions: parseDefinitions(response.body)}
  } catch (error) {
    return {state: 'failed', reason: `HEAD's definitions didn't read: ${error instanceof Error ? error.message : String(error)}`}
  }
}

/**
 * Compares a pair for one projection, as one job: its change count, or why it failed; nothing when it was cancelled
 * (the job is cancelled too).
 */
export async function countChanges(
  runner: Runner,
  projection: string,
  pair: RevisionPair,
  signal: AbortSignal,
): Promise<{count: number} | {failed: string} | undefined> {
  try {
    const created = await runner.request(
      {method: 'POST', path: '/api/jobs', body: {projectionId: projection, before: pair.before, after: pair.after}},
      signal,
    )
    if (created.status !== statusAccepted) throw new Error(readable(created.status, created.body))
    let job = decodeRunnerResponse('job', created.body)
    const {id} = job
    while (job.status === 'running') {
      if (signal.aborted) {
        await runner.request({method: 'POST', path: `/api/jobs/${id}/cancel`, body: {}}).catch(noop)
        return undefined
      }
      await new Promise(resolve => {
        setTimeout(resolve, jobPollMs)
      })
      const polled = await runner.request({method: 'GET', path: `/api/jobs/${id}`}, signal)
      if (polled.status !== statusOk) throw new Error(readable(polled.status, polled.body))
      job = decodeRunnerResponse('job', polled.body)
    }
    const count = jobChangeCount(job)
    return count === undefined ? {failed: job.diagnostics.map(item => item.message).join('; ') || 'The comparison failed'} : {count}
  } catch (error) {
    if (signal.aborted) return undefined
    return {failed: error instanceof Error ? error.message : String(error)}
  }
}
