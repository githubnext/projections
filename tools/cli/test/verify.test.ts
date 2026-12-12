import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {join} from 'node:path'
import test from 'node:test'
import {pathToFileURL} from 'node:url'
import {workspaceRoot} from '../src/lib/repo.ts'
import {arrayOf, isRecord, isString, optional, shape} from '../src/lib/guards.ts'

// The proofs themselves need Verus (`tools verify`, and the verus CI job); these check what can go stale without it.
const verified = join(workspaceRoot, 'packages/engine/verified')
const isFunction = (value: unknown): value is () => unknown => typeof value === 'function'

/** What calling `exported`, a function one of the verified engine's scripts exports, returns. */
async function call(script: string, exported: string): Promise<unknown> {
  const module: unknown = await import(pathToFileURL(join(verified, 'scripts', script)).href)
  const exportedFunction = isRecord(module) ? module[exported] : undefined
  assert.ok(isFunction(exportedFunction), `scripts/${script} exports no function ${exported}`)
  return exportedFunction()
}

const isPair = (value: unknown): value is [string, string] => Array.isArray(value) && value.length === 2 && value.every(isString)
const isMutants = arrayOf(
  shape({file: isString, name: isString, from: isString, to: isString, clause: isString, also: optional(arrayOf(isPair))}),
)

test('Cargo.toml uses the verus_builtin_macros version verus.toml pins', async () => {
  assert.deepEqual(await call('verify.mjs', 'consistent'), [])
  const pins = await call('verify.mjs', 'pins')
  assert.ok(shape({release: isString})(pins), `pins() returned ${JSON.stringify(pins)}`)
  assert.match(pins.release, /^0\.\d{4}\.\d{2}\.\d{2}\.[0-9a-f]{7}$/u)
})

test('every mutant names a clause and plants a change its module still contains', async () => {
  const mutants = await call('mutants.mjs', 'mutants')
  assert.ok(isMutants(mutants), 'mutants() returns each mutant with its file, name, change and clause')
  assert.ok(mutants.length > 0)
  const names = new Set<string>()
  for (const mutant of mutants) {
    assert.ok(!names.has(mutant.name), `duplicate mutant ${mutant.name}`)
    names.add(mutant.name)
    const source = readFileSync(join(verified, 'src', mutant.file), 'utf8')
    const changes: [string, string][] = [[mutant.from, mutant.to], ...(mutant.also ?? [])]
    for (const [from, to] of changes) {
      assert.ok(source.includes(from), `${mutant.name}: src/${mutant.file} no longer contains ${JSON.stringify(from)}`)
      assert.notEqual(from, to, mutant.name)
    }
    assert.ok(source.includes(mutant.clause), `${mutant.name}: no clause ${JSON.stringify(mutant.clause)}`)
  }
})
