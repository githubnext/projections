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
import {Flow, Passes} from '../src/decomposition.ts'
import {compose} from '../src/decomposition-testing.ts'
import {estimateTokens, tokenPieces} from '../src/extractor/tokens.ts'
import {fail, readRequest, request, result, warn} from '../src/extractor.ts'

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
  // An error is its message only from an extractor that failed and wrote nothing: one that also wrote, or exited 0,
  // broke the protocol, and the case says so.
  const error = run.status !== 0 && !run.stdout ? /^error: (.*)$/mu.exec(run.stderr) : null
  return error ? {error: error[1]} : {error: `the extractor exited with ${run.status}, stdout ${JSON.stringify(run.stdout)}: ${run.stderr}`}
}

/** A composition case: its passes, each recording its name in the flow's analysis (one named `fails` fails), composed. */
async function composition(testCase) {
  const pass = name => ({
    name,
    run: flow => {
      if (name === 'fails') throw new Error('the pass `fails` ran')
      flow.analysis.push(name)
    },
  })
  let passes = new Passes(testCase.passes.map(pass))
  for (const [operation, name, argument] of testCase.operations) {
    if (operation === 'replace') passes = passes.replace(name, pass(argument))
    else if (operation === 'without') passes = passes.without(name)
    else passes = passes[operation](name, ...argument.map(pass))
  }
  if (!testCase.run) return {value: passes.passes.map(each => each.name)}
  const flow = new Flow([], [])
  await passes.run(flow)
  return {value: flow.analysis}
}

/** A preservation case: the harness over the built-in's extraction and the extension's (`again` the second time). */
async function preservation(testCase) {
  let runs = 0
  const extend = () => (++runs > 1 && testCase.again ? testCase.again : testCase.extended)
  const {added} = await compose({builtIn: () => structuredClone(testCase.builtIn), extend: () => structuredClone(extend())})
  return {value: {added}}
}

const families = {
  protocol,
  'round-trip': testCase =>
    testCase.message === 'request'
      ? {value: requestFrom(JSON.stringify(testCase.value)).toJSON()}
      : {value: structuredClone(testCase.value)},
  composition,
  preservation,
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
