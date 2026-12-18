// The shared extractor SDK conformance cases on Windows, where paths differ: through the TypeScript and Python SDKs,
// which windows-node runs with the CLI's other Node suites. Elsewhere `npm run tools -- test sdk-conformance` runs every
// SDK's, in public-product, so this skips.
import assert from 'node:assert/strict'
import {spawnSync} from 'node:child_process'
import {join} from 'node:path'
import {fileURLToPath} from 'node:url'
import {test} from 'node:test'

const root = fileURLToPath(new URL('../../../', import.meta.url))

test('the TypeScript and Python SDKs pass their conformance cases on Windows', {skip: process.platform !== 'win32'}, () => {
  const runner = join(root, 'tools/scripts/sdk-conformance.mjs')
  const run = spawnSync(process.execPath, [runner, '--sdk', 'typescript', '--sdk', 'python'], {cwd: root, encoding: 'utf8'})
  assert.equal(run.status, 0, `${run.stdout}${run.stderr}`)
})
