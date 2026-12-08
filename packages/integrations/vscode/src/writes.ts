// What Adopt previews and writes (`POST /api/adopt`), without VS Code, for tests. The shapes are the runner API's,
// from the shared schemas, which decode them.
import {decodeRunnerResponse, type OnboardingWrite} from '@githubnext/projections-schemas/runner'
import type {RunnerReply} from './runner.js'

export type {ExploreCandidate, OnboardingFile, OnboardingWrite} from '@githubnext/projections-schemas/runner'

/** What the commands accept from another extension or a test: skip the pick, and stop after the preview. */
export interface OnboardingArguments {
  /** Adopt: the candidates to adopt, instead of asking. */
  projections?: string[]
  /** Adopt: bookmarks per projection from the latest sweep (0-20). */
  bookmarks?: number
  /** `false`: preview only, writing nothing. */
  write?: boolean
}

/** The backend's message for a refused request: its first diagnostic, else the body. */
export function refusal(response: RunnerReply): string {
  const body = response.body as {diagnostics?: {message?: unknown}[]} | string | null
  const message = typeof body === 'object' && body !== null ? body.diagnostics?.[0]?.message : body
  return `${typeof message === 'string' && message ? message : JSON.stringify(response.body)} (${response.status})`
}

/** An Adopt preview or result, decoded by its schema; a `RunnerResponseError` says where it doesn't match. */
export function parseWrite(value: unknown): OnboardingWrite {
  return decodeRunnerResponse('adopt', value)
}
