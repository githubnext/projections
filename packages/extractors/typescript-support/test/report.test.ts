import assert from 'node:assert/strict'
import test from 'node:test'
import {ExtractorFailure, failureOf} from '../src/report.ts'

test('a wrapped failure keeps its summary, location and explanation with the wrapper context', () => {
  const first = {message: 'Missing owner', path: 'shop.ts', line: 1}
  const cause = new ExtractorFailure('A service needs an owner', first, 'Add an owner to the service')
  const error = new Error('Pass "house-rules" failed', {cause})
  const failure = failureOf(error)
  assert.equal(failure.summary, 'Pass "house-rules" failed: A service needs an owner')
  assert.deepEqual(failure.first, first)
  assert.equal(failure.message, 'Pass "house-rules" failed\nAdd an owner to the service')
  assert.equal(failure.cause, error)
  assert.equal(failureOf(cause), cause)
})

test('nested ordinary errors keep their context and the underlying reason', () => {
  const error = new Error('Pass "house-rules" failed', {
    cause: new Error('Cannot read owners', {cause: new Error('File missing\ndetails')}),
  })
  const failure = failureOf(error)
  assert.equal(failure.summary, 'Pass "house-rules" failed: Cannot read owners: File missing')
  assert.equal(failure.message, 'Pass "house-rules" failed\nCannot read owners\nFile missing\ndetails')
})

test('cyclic error causes terminate without losing their messages', () => {
  const first = new Error('First')
  const second = new Error('Second', {cause: first})
  first.cause = second
  assert.equal(failureOf(first).summary, 'First: Second')
})
