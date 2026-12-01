import {test} from 'node:test'
import assert from 'node:assert/strict'
import {statusText} from '../dist/ui/viewer/state.js'

const state = {projection: 'di-hero'}

test("an extraction leaves the viewer's status line empty: the stage says so", () => {
  assert.equal(statusText(state, {status: 'extracting'}), '')
})

test('a failed extraction and a missing trust still say so in the status line', () => {
  assert.match(statusText(state, {status: 'failed'}), /extractor didn't run/u)
  assert.equal(statusText(state, {status: 'trust'}), 'Needs trust')
})

test("a failed renderer build says the page shows the renderer's last build when it has one", () => {
  assert.match(statusText(state, {status: 'ok'}, 'failed'), /renderer didn't build/u)
  assert.match(statusText(state, {status: 'ok'}, 'failed', true), /didn't rebuild: this is its last build/u)
})
