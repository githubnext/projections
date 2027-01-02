import assert from 'node:assert/strict'
import {mkdirSync, mkdtempSync, readFileSync, writeFileSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join} from 'node:path'
import test from 'node:test'
import {extraction} from '../src/extractor/result.ts'
import {fixtureRequest, isolated, matchGolden, UPDATE_GOLDEN} from '../src/extractor/testing.ts'

test('a fixture request reads a directory as the revision, with the inputs it is given', () => {
  const root = mkdtempSync(join(tmpdir(), 'projections-fixture-'))
  mkdirSync(join(root, 'config'))
  writeFileSync(join(root, 'config', 'flags.json'), '{}')
  const request = fixtureRequest(root, {inputs: {file: 'config/flags.json'}, trusted: true})
  assert.equal(request.root, root)
  assert.deepEqual(request.files(), ['config/flags.json'])
  assert.deepEqual(request.inputs, {file: 'config/flags.json'})
  assert.equal(request.trusted, true)
})

test('each isolated extraction records only its own subject', () => {
  const root = mkdtempSync(join(tmpdir(), 'projections-fixture-'))
  const request = fixtureRequest(root)
  const absent = isolated(() => {
    request.subjectExists('flags.json')
    return extraction()
  })
  assert.equal(absent.presence, 'absent')
  writeFileSync(join(root, 'flags.json'), '{}')
  const present = isolated(() => {
    fixtureRequest(root).subjectExists('flags.json')
    return extraction()
  })
  assert.equal(present.presence, 'present')
  assert.equal(present.missingInputs, undefined)
})

test('an anchor only the declared scope holds counts only files within the scope', () => {
  const root = mkdtempSync(join(tmpdir(), 'projections-fixture-'))
  mkdirSync(join(root, 'notes'))
  writeFileSync(join(root, 'notes', 'a.txt'), 'a')
  const request = fixtureRequest(root)
  const {repository} = request.toJSON()
  Object.assign(repository, {scope: ['other'], declaredScope: ['notes/**']})
  isolated(() => {
    assert.equal(request.subjectExists('notes'), false)
    return extraction()
  })
})

test('a glob anchor is checked before its . and .. steps are dropped', () => {
  const root = mkdtempSync(join(tmpdir(), 'projections-fixture-'))
  writeFileSync(join(root, 'a.txt'), 'a')
  const request = fixtureRequest(root)
  isolated(() => {
    assert.equal(request.subjectMatches('src/../*.txt'), true)
    assert.equal(request.subjectMatches('.//*.txt'), true)
    assert.equal(request.subjectMatchesAny(['./src/..//*.txt']), true)
    if (process.platform === 'win32') assert.throws(() => request.subjectMatches('C:/../*.txt'), /isn't within the repository/u)
    assert.throws(() => request.subjectMatches('bad\0/../*.txt'), /The anchor "bad\\u0000\/\.\.\/\*\.txt" isn't within the repository/u)
    assert.throws(() => request.subjectMatches('bad\\x/../*.txt'), /Use \/ to separate the folders of a declared path/u)
    return extraction()
  })
})

test('a golden file is written on request and then holds the value to', () => {
  const file = join(mkdtempSync(join(tmpdir(), 'projections-golden-')), 'expected', 'extraction.json')
  const given = process.env[UPDATE_GOLDEN]
  const updating = (on: boolean) => {
    if (on) process.env[UPDATE_GOLDEN] = '1'
    else Reflect.deleteProperty(process.env, UPDATE_GOLDEN)
  }
  try {
    updating(false)
    assert.throws(() => matchGolden(file, {a: 1}), /No golden file .*PROJECTIONS_UPDATE_GOLDEN=1/u)
    updating(true)
    matchGolden(file, {a: 1})
    updating(false)
    assert.equal(readFileSync(file, 'utf8'), '{\n  "a": 1\n}\n')
    matchGolden(file, {a: 1})
    assert.throws(() => matchGolden(file, {a: 2}), /differs from the value/u)
  } finally {
    if (given === undefined) updating(false)
    else process.env[UPDATE_GOLDEN] = given
  }
})
