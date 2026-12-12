import {Value} from 'typebox/value'
import {runnerResponses, type RunnerResponse, type RunnerResponseName} from './api.js'

/** A runner response that doesn't match its schema: the request it answered, and where and why it doesn't. */
export class RunnerResponseError extends Error {
  override name = 'RunnerResponseError'
  /** The request, such as `GET /api/explore`. */
  readonly request: string
  /** The JSON pointer of the value that doesn't match, `''` for the whole response. */
  readonly pointer: string
  readonly reason: string

  constructor(request: string, pointer: string, reason: string) {
    super(`The local runner's response to ${request} is invalid at ${pointer || 'its root'}: ${reason}`)
    this.request = request
    this.pointer = pointer
    this.reason = reason
  }
}

interface Failure {
  keyword: string
  instancePath: string
  params: Record<string, unknown>
  message: string
}

const depth = (failure: Failure) => (failure.instancePath ? failure.instancePath.split('/').length : 0)

function failureReason(failure: Failure): string {
  if (failure.keyword === 'enum') {
    const allowed: unknown = failure.params.allowedValues
    return `must be one of ${Array.isArray(allowed) ? allowed.map(item => JSON.stringify(item)).join(', ') : JSON.stringify(allowed)}`
  }
  if (failure.keyword === 'const') return `must be ${JSON.stringify(failure.params.allowedValue)}`
  return failure.message
}

/** The most specific failure: the deepest value's, with a union's alternatives' types together ("string or null"). */
function explain(failures: Failure[]): {pointer: string; reason: string} {
  const deepest = failures.reduce((best, failure) => (depth(failure) > depth(best) ? failure : best))
  const here = failures.filter(failure => failure.instancePath === deepest.instancePath && failure.keyword !== 'anyOf')
  const types = here.filter(failure => failure.keyword === 'type').map(failure => String(failure.params.type))
  return {
    pointer: deepest.instancePath,
    reason: here.length && types.length === here.length ? `must be ${[...new Set(types)].join(' or ')}` : failureReason(here[0] ?? deepest),
  }
}

/**
 * Whether `value` is a well-formed `name` response, for a value whose absence is expected (a notification a newer
 * runner shaped differently, say) rather than a failure to report; otherwise decode it with `decodeRunnerResponse`.
 */
export function isRunnerResponse<N extends RunnerResponseName>(name: N, value: unknown): value is RunnerResponse<N> {
  return Value.Check(runnerResponses[name].schema, value)
}

/**
 * The runner's response `value` as `name`'s type, once its schema accepts it; otherwise a `RunnerResponseError`.
 * Uses TypeBox's interpreting checker, which needs no `eval`, so it runs under the Inspector's content security policy.
 */
export function decodeRunnerResponse<N extends RunnerResponseName>(name: N, value: unknown): RunnerResponse<N> {
  const {request, schema} = runnerResponses[name]
  if (isRunnerResponse(name, value)) return value
  const failures = [...Value.Errors(schema, value)] as Failure[]
  const {pointer, reason} = failures.length ? explain(failures) : {pointer: '', reason: 'does not match its schema'}
  throw new RunnerResponseError(request, pointer, reason)
}
