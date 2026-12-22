/*
 * Every fact about the repository, its revisions and GitHub that the extension shows, asked of the CLI (its folder's
 * `projections serve --stdio` backend), never of `git`, `gh` or the network directly: what a view shows and what its
 * choices are called (`GET /api/view`), each projection's uncommitted edits, the files that changed between two trees, a
 * scope's identity, and the open pull requests. A "HEAD changed" event or a `changes` notification only triggers asking
 * again. Nothing here imports VS Code.
 */
import {decodeRunnerResponse, type RunnerResponse, type ViewDescription} from '@githubnext/projections-schemas/runner'
import {statusOk} from './constants.ts'
import {readable} from './folder-model/requests.ts'
import type {RevisionPair} from './projections/pairs.ts'
import type {Runner} from './runner.ts'

/** What to describe (`GET /api/view`): a choice and its pair or title, as a host remembers it, or the opening choice. */
export interface ViewInput {
  choice?: string | undefined
  pair?: RevisionPair | undefined
  title?: string | undefined
  /** The pair stays as it is, rather than the choice resolving again as refs move. */
  hold?: boolean
  /** A pinned tab's pair: held, and its title says so. */
  pinned?: boolean
  /** List every choice the repository offers, each with whether it applies here. */
  choices?: boolean
  projection?: string | undefined
  definitionRevision?: string | undefined
}

/** The opening choice projection tabs use: the person's own work (Branch changes, Uncommitted changes, Current state). */
export const tabOpening = 'local-edits'

/** `GET /api/view`'s path for `input`, opening as VS Code's tabs do. */
export function viewPath(input: ViewInput): string {
  const query = new URLSearchParams({opening: tabOpening})
  const set = (name: string, value: string | undefined) => {
    if (value !== undefined && value !== '') query.set(name, value)
  }
  set('choice', input.choice)
  set('before', input.pair?.before)
  set('after', input.pair?.after)
  set('title', input.title)
  set('projection', input.projection)
  set('definitionRevision', input.definitionRevision)
  if (input.hold) query.set('hold', 'true')
  if (input.pinned) query.set('pinned', 'true')
  if (input.choices) query.set('choices', 'true')
  return `/api/view?${query.toString()}`
}

/** The backend's answer to a `GET` of `path`, decoded as `name`; throws with its diagnostics when it refused. */
async function read<N extends Parameters<typeof decodeRunnerResponse>[0]>(
  runner: Pick<Runner, 'request'>,
  name: N,
  path: string,
  signal?: AbortSignal,
): Promise<RunnerResponse<N>> {
  const reply = await runner.request({method: 'GET', path}, signal)
  if (reply.status !== statusOk) throw new Error(readable(reply.status, reply.body))
  return decodeRunnerResponse(name, reply.body)
}

/** What a view shows, described by the CLI once for every surface. */
export function describeView(runner: Pick<Runner, 'request'>, input: ViewInput, signal?: AbortSignal): Promise<ViewDescription> {
  return read(runner, 'view', viewPath(input), signal)
}

/** Each projection's uncommitted edits: `edited` (with its key, which changes whenever they do) or `new`. */
export async function definitionEdits(runner: Pick<Runner, 'request'>) {
  const {edits, prefix} = await read(runner, 'definitionEdits', '/api/definition-edits')
  const states = new Map<string, 'edited' | 'new'>()
  const keys = new Map<string, string>()
  for (const [id, {state, key}] of Object.entries(edits)) {
    states.set(id, state)
    if (key) keys.set(id, key)
  }
  return {states, keys, prefix}
}

/**
 * The trees of `from` and `to` (revisions, trees or `working-tree`, its untracked files included) and the
 * repository-relative files that differ between them, with the project's prefix; nothing when the CLI can't say.
 */
export function changedFiles(runner: Pick<Runner, 'request'>, from: string, to: string) {
  const query = new URLSearchParams({from, to})
  return read(runner, 'files', `/api/files?${query.toString()}`).catch(() => undefined)
}

/** A scope's identity in a tree, as local execution records `scopedTree`; nothing when the CLI can't say. */
export async function scopedTree(runner: Pick<Runner, 'request'>, tree: string, scope: readonly string[]): Promise<string | undefined> {
  const query = new URLSearchParams({tree, scope: JSON.stringify(scope)})
  return (await read(runner, 'scopedTree', `/api/scoped-tree?${query.toString()}`).catch(() => undefined))?.scopedTree
}

/** The commits refs name here (`working-tree` and unknown refs name none), as the CLI resolves a pair's sides. */
export async function resolveCommits(runner: Pick<Runner, 'request'>, pair: RevisionPair): Promise<(string | undefined)[]> {
  const view = await describeView(runner, {pair, hold: true}).catch(() => undefined)
  return [view?.before?.commit ?? undefined, view?.after.commit ?? undefined]
}

/** The repository's open pull requests, from the CLI (which asks the GitHub CLI), or why it can't list them. */
export function pullRequests(runner: Pick<Runner, 'request'>) {
  return read(runner, 'pulls', '/api/pulls')
}

/**
 * The current branch's open pull request alone, from the CLI, which asks the GitHub CLI only with remote use on
 * (`projections.remote`): the Viewing view asks without the person choosing anything.
 */
export function branchPullRequest(runner: Pick<Runner, 'request'>) {
  return read(runner, 'pulls', '/api/pulls?for=branch')
}

/** The pair a pull request compares here, its head fetched by the CLI when it isn't here yet. */
export async function pullRequestPair(
  runner: Pick<Runner, 'request'>,
  pull: {number: number; headRefOid: string; baseRefName: string},
): Promise<RevisionPair> {
  const reply = await runner.request({
    method: 'POST',
    path: '/api/pulls/pair',
    body: {number: pull.number, headRefOid: pull.headRefOid, baseRefName: pull.baseRefName},
  })
  if (reply.status !== statusOk) throw new Error(readable(reply.status, reply.body))
  const pair = decodeRunnerResponse('pullPair', reply.body)
  return {before: pair.before, after: pair.after}
}
