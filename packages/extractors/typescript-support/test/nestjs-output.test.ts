// nestjs-di's output, byte for byte, on every fixture in fixtures/nestjs-output: the helper's stdout (the extraction,
// or the failure report) for each run is the one the helper wrote before nestjs-di became a composition of its library
// (`PROJECTIONS_UPDATE_GOLDEN=1` writes them instead).
import assert from 'node:assert/strict'
import {readFile, writeFile} from 'node:fs/promises'
import {test} from 'node:test'
import {fileURLToPath} from 'node:url'
import {runHelper} from './helper.ts'
import {nestCheckout, nestRequest, nestRevision, nestRuns} from './nestjs-runs.ts'

for (const run of nestRuns) {
  test(`nestjs-di writes the same bytes for ${run.name}`, async () => {
    const root = await nestRevision(run.overlays)
    const result = await runHelper('nestjs-di', nestRequest(root, run.inputs, run.trusted), await nestCheckout())
    const file = fileURLToPath(new URL(`./fixtures/nestjs-output/${run.name}.json`, import.meta.url))
    // Kept formatted; the helper writes it on one line, and parsing keeps every key's order and value.
    const stdout: unknown = JSON.parse(result.stdout)
    const output = {status: result.status, stdout}
    if (process.env.PROJECTIONS_UPDATE_GOLDEN === '1') {
      await writeFile(file, `${JSON.stringify(output, null, 2)}\n`)
      return
    }
    const golden: unknown = JSON.parse(await readFile(file, 'utf8'))
    assert.ok(typeof golden === 'object' && golden !== null && 'status' in golden && 'stdout' in golden, `${file} is not a golden`)
    assert.equal(result.status, golden.status, result.stderr)
    assert.equal(result.stdout, JSON.stringify(golden.stdout))
  })
}
