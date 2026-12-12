import assert from 'node:assert/strict'
import {mkdtempSync, rmSync, writeFileSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join} from 'node:path'
import test from 'node:test'
import {arrayOf, firstGroups, isNumber, isString, oneOf, optional, parseJson, present, shape} from '../src/lib/guards.ts'
import {readJson} from '../src/lib/repo.ts'

test('a shape checks the fields it names, lets optional ones be missing and leaves the rest alone', () => {
  const manifest = shape({name: isString, version: optional(isString), tags: optional(arrayOf(isString))})
  assert.equal(manifest({name: 'a'}), true)
  assert.equal(manifest({name: 'a', version: '1', private: true}), true)
  assert.equal(manifest({name: 'a', version: 1}), false)
  assert.equal(manifest({version: '1'}), false)
  assert.equal(manifest(['a']), false)
  assert.equal(manifest(null), false)
  assert.equal(shape({status: oneOf('pass', 'fail')})({status: 'skip'}), false)
})

test('JSON that is not what was expected is an error naming where it came from', () => {
  assert.deepEqual(parseJson('{"count": 2}', shape({count: isNumber}), 'the report'), {count: 2})
  assert.throws(
    () => parseJson('{"count": "2"}', shape({count: isNumber}), 'the report'),
    /^Error: the report isn't the JSON expected: \{"count": "2"\}$/u,
  )
  const root = mkdtempSync(join(tmpdir(), 'tools-guards-'))
  try {
    writeFileSync(join(root, 'package.json'), '{"scripts": ["build"]}')
    assert.throws(
      () => readJson(root, 'package.json', shape({scripts: optional(arrayOf(isNumber))})),
      /package\.json isn't the JSON expected/u,
    )
    assert.equal(readJson(root, 'missing.json', shape({})), undefined)
  } finally {
    rmSync(root, {recursive: true, force: true})
  }
})

test('a value that should be there and is not is an error saying what is missing', () => {
  assert.equal(present(0, 'zero'), 0)
  assert.throws(() => present(new Map<string, number>().get('app'), "app's index"), /^Error: app's index is missing$/u)
})

test('first groups: one per match, none for a match where the group took no part', () => {
  assert.deepEqual(firstGroups('"a" b "c"', /"([^"]+)"/gu), ['a', 'c'])
  assert.deepEqual(firstGroups('x=1 y', /x=(\d)|y/gu), ['1'])
})
