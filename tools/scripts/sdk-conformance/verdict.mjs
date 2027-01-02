// How the conformance runner (../sdk-conformance.mjs) judges a driver's answer to a case: the error it expects, any
// error at all, or the value its family expects.
import {isDeepStrictEqual} from 'node:util'
import {resultVerdict} from './result-cases.mjs'
import {failuresVerdict} from './tool-cases.mjs'

/** The families whose answers hold the paths of the case's files, which Windows writes with `\\`. */
const pathFamilies = new Set(['protocol'])

/** `value` with Windows separators written as `/`, as the cases are, in a family whose answers hold paths. */
const portable = (family, value) => (pathFamilies.has(family) ? JSON.parse(JSON.stringify(value).replaceAll('\\\\', '/')) : value)

/** `value`'s fields that `wanted` has. */
const pick = (value, wanted) => Object.fromEntries(Object.keys(wanted).map(key => [key, value?.[key]]))

/** The families whose cases are judged their own way, beyond comparing a successful answer with what is expected. */
const ownVerdicts = {
  failures: (family, testCase, answer) => failuresVerdict(testCase, answer, (logged, judged) => matched(family, judged, logged)),
  result: (_family, testCase, answer) => resultVerdict(testCase, answer),
}

/** Whether a driver's answer is what the case expects, and if not, why. */
export function verdict(family, testCase, answer) {
  if (testCase.refused) {
    return answer.error === undefined ? `expected it refused, got ${JSON.stringify(answer)}` : undefined
  }
  if (testCase.error !== undefined) {
    return answer.error === testCase.error
      ? undefined
      : `expected the error ${JSON.stringify(testCase.error)}, got ${JSON.stringify(answer)}`
  }
  if (testCase.errorStartsWith !== undefined) {
    return answer.error?.startsWith(testCase.errorStartsWith)
      ? undefined
      : `expected an error starting ${JSON.stringify(testCase.errorStartsWith)}, got ${JSON.stringify(answer)}`
  }
  if (answer.error !== undefined) return `failed: ${answer.error}`
  return (ownVerdicts[family] ?? matched)(family, testCase, answer)
}

/** Whether a successful `answer` is what `testCase` expects. */
function matched(family, testCase, answer) {
  const expected = portable(family, expectation(family, testCase))
  const value = family === 'tokens' && !testCase.pieces ? {expected: answer.value?.expected} : portable(family, answer.value)
  const wanted = family === 'tokens' && answer.value?.pieces === undefined ? {expected: expected.expected} : expected
  return isDeepStrictEqual(family === 'tokens' ? pick(value, wanted) : value, wanted)
    ? undefined
    : `expected ${JSON.stringify(wanted)}, got ${JSON.stringify(value)}`
}

/** What a successful answer's value must be. */
function expectation(family, testCase) {
  switch (family) {
    case 'protocol':
      return testCase.expected ?? testCase.report
    case 'round-trip':
      return testCase.value
    case 'tokens':
      return {expected: testCase.expected, ...(testCase.pieces ? {pieces: testCase.pieces} : {})}
    default:
      return testCase.expected
  }
}
