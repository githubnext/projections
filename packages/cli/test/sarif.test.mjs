// The SARIF the CLI writes (`projections enforce --sarif`, `show --all --sarif`) is valid SARIF 2.1.0: its golden file,
// which the CLI's unit tests hold the emitter to (src/verification/sarif/tests.rs), against the official schema
// (fixtures/sarif, vendored from microsoft/sarif-sdk), and against what GitHub code scanning reads of it. Needs no
// built CLI.
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import test from 'node:test'
import Ajv2020 from 'ajv/dist/2020.js'

const fixture = name => JSON.parse(readFileSync(new URL(`fixtures/sarif/${name}`, import.meta.url), 'utf8'))
const log = fixture('golden.sarif.json')

test('the golden SARIF log is valid SARIF 2.1.0', () => {
  const ajv = new Ajv2020({allErrors: true, strict: false})
  // The schema's formats. A URI reference (a result's file) is relative to the repository and never holds a space.
  ajv.addFormat('uri', value => URL.canParse(value))
  ajv.addFormat('uri-reference', value => !/\s/u.test(value) && URL.canParse(value, 'https://repository.invalid/'))
  ajv.addFormat('date-time', value => !Number.isNaN(Date.parse(value)))
  ajv.addFormat('uuid', /^[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}$/iu)
  const validate = ajv.compile(fixture('sarif-2.1.0.schema.json'))
  assert.equal(validate(log), true, JSON.stringify(validate.errors, null, 2))
  assert.equal(log.version, '2.1.0')
})

test('every result has what code scanning needs to show and track it', () => {
  const [run] = log.runs
  assert.equal(run.tool.driver.name, 'Projections')
  for (const rule of run.tool.driver.rules) {
    assert.ok(['error', 'warning'].includes(rule.defaultConfiguration.level), rule.id)
    assert.equal(rule.properties['problem.severity'], rule.defaultConfiguration.level, rule.id)
    // Structural rules aren't security findings.
    assert.equal(rule.properties['security-severity'], undefined, rule.id)
  }
  for (const result of run.results) {
    assert.equal(run.tool.driver.rules[result.ruleIndex].id, result.ruleId)
    const {uri, uriBaseId} = result.locations[0].physicalLocation.artifactLocation
    assert.equal(uriBaseId, '%SRCROOT%')
    // Repository-relative, `/`-separated.
    assert.match(uri, /^[^/\\][^\\]*$/u)
    assert.match(result.partialFingerprints.primaryLocationLineHash, /^[0-9a-f]{32}$/u)
  }
})
