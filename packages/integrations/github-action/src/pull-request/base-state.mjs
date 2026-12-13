// What a comparison's base adds when it wasn't compared, checked before the comment command trusts it: the index comes
// from an artifact. No dependencies.
import {commitSha} from '../lib.mjs'
import {maxBaseRuns} from './lib.mjs'

/** A base branch run ID: a positive integer, which the comment prints as it is. */
const runId = value => Number.isSafeInteger(value) && value > 0

/** Each optional field of a base that wasn't compared, and what it must be. */
const baseFields = {
  pending: value => value === true,
  finished: value => Array.isArray(value) && value.length <= maxBaseRuns && value.every(runId),
  moved: (value, base) => commitSha.test(String(value)) && Boolean(base.missing),
}

/** The first of a base's optional fields that isn't as it should be, or undefined when each is. */
export function invalidBaseField(base) {
  return Object.keys(baseFields).find(field => base[field] !== undefined && !baseFields[field](base[field], base))
}
