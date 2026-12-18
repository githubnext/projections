// The TypeScript SDK's conformance driver (docs/contracts/extractors.md#conformance): reads one case,
// `{"family", "case"}`, on stdin and writes `{"value"}` or `{"error"}` on stdout. It runs the SDK's source as an
// extractor imports it. A protocol case runs as an extractor does, in a process of its own with the request on stdin,
// so `result()` and `fail()` write and exit as they do for the runner.
import {spawnSync} from 'node:child_process'
import {closeSync, mkdtempSync, openSync, readFileSync, rmSync, writeFileSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join} from 'node:path'
import {fileURLToPath} from 'node:url'
import * as contract from '../src/extractor/constants/contract.generated.ts'
import {estimateTokens, tokenPieces} from '../src/extractor/tokens.ts'
import {basis, basisDigest, canonicalJson, fail, generations, readRequest, request, result, warn} from '../src/extractor.ts'

/** A contract constant's name as this SDK spells it: `maxWarnings` is `MAX_WARNINGS`. */
const screaming = name => name.replaceAll(/[A-Z]/gu, letter => `_${letter}`).toUpperCase()

/** A request read from `text` as `readRequest` reads stdin. */
function requestFrom(text) {
  const directory = mkdtempSync(join(tmpdir(), 'projections-conformance-'))
  const file = join(directory, 'request.json')
  writeFileSync(file, text)
  const descriptor = openSync(file, 'r')
  try {
    return readRequest(descriptor)
  } finally {
    closeSync(descriptor)
    rmSync(directory, {recursive: true, force: true})
  }
}

/** A protocol case, run in this process as an extractor: what it writes, or `error: <message>` on stderr. */
function extract(testCase) {
  if (testCase.accessors) {
    process.stdout.write(JSON.stringify(Object.fromEntries(testCase.accessors.map(name => [name, request[name] ?? null]))))
    return
  }
  const checked = (testCase.checks ?? []).map(([name, argument]) => request[name](argument))
  for (const warning of testCase.warnings ?? []) warn(warning)
  if (testCase.fail) fail(...testCase.fail)
  if (testCase.result) result(testCase.result)
  else process.stdout.write(JSON.stringify(checked))
}

/** A protocol case, run as an extractor runs: its stdout's value, its failure report, or its message. */
function protocol(testCase) {
  const input = testCase.stdinText ?? JSON.stringify(testCase.stdin)
  const run = spawnSync(process.execPath, [...process.execArgv, fileURLToPath(import.meta.url), '--extract'], {
    input,
    encoding: 'utf8',
    env: {...process.env, PROJECTIONS_CONFORMANCE_CASE: JSON.stringify(testCase)},
  })
  // fail() writes its report on stdout and exits with status 1; anything else that writes exits with 0.
  if (run.status === (testCase.fail ? 1 : 0) && run.stdout) return {value: JSON.parse(run.stdout)}
  const error = /^error: (.*)$/mu.exec(run.stderr)
  return error ? {error: error[1]} : {error: `the extractor exited with ${run.status}: ${run.stderr}`}
}

/** A canonical case's value, with the number it names in place of every `@nonFinite`. */
function withNonFinite(value, number) {
  if (value === '@nonFinite') return number
  if (Array.isArray(value)) return value.map(item => withNonFinite(item, number))
  if (value && typeof value === 'object') {
    return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, withNonFinite(item, number)]))
  }
  return value
}

/** A generations case: the basis, its digest and, with a store, the value stored for the case's path. */
async function generated(testCase) {
  const made = basis(testCase.parts, testCase.verbatim ? {verbatim: ['model', ...testCase.verbatim]} : {})
  const value = {basis: made, digest: basisDigest(made)}
  if (!testCase.request) return {value}
  const store = await generations(testCase.request)
  return {value: {...value, stored: store.get(testCase.path, made) ?? null}}
}

const families = {
  protocol,
  'round-trip': testCase =>
    testCase.message === 'request'
      ? {value: requestFrom(JSON.stringify(testCase.value)).toJSON()}
      : {value: structuredClone(testCase.value)},
  files: testCase => ({value: requestFrom(JSON.stringify(testCase.request)).files()}),
  canonical: testCase => ({value: canonicalJson(withNonFinite(testCase.value, Number(testCase.nonFinite)))}),
  generations: generated,
  contract: testCase => ({value: contract[screaming(testCase.name)] ?? null}),
  tokens: testCase => {
    const settings = {estimator: testCase.estimator, ...(testCase.family ? {family: testCase.family} : {})}
    return {value: {expected: estimateTokens(testCase.text, settings), pieces: tokenPieces(testCase.text, testCase.estimator)}}
  },
}

if (process.argv.includes('--extract')) {
  try {
    extract(JSON.parse(process.env.PROJECTIONS_CONFORMANCE_CASE))
  } catch (error) {
    process.stderr.write(`error: ${error.message}\n`)
    process.exitCode = 1
  }
} else {
  const {family, case: testCase} = JSON.parse(readFileSync(0, 'utf8'))
  let answer
  try {
    answer = families[family] ? await families[family](testCase) : {error: `this driver has no family ${family}`}
  } catch (error) {
    answer = {error: error.message}
  }
  process.stdout.write(JSON.stringify(answer))
}
