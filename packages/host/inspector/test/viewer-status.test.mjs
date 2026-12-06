import {test} from 'node:test'
import assert from 'node:assert/strict'
import {statusText} from '../dist/ui/viewer/state.js'
import {viewerMark} from '../dist/ui/viewer/page.js'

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

test('the page is ready for a screenshot only once its renderer has painted, and names a renderer slow to paint', () => {
  const renderer = {name: 'graph', title: 'Graph'}
  const pane = status => ({status})
  // A renderer slow to signal readiness: its frame still loads, then has painted an earlier frame, then the view.
  const loading = {renderer, paint: 'loading', playing: false, panes: {main: pane('loading')}}
  const painting = {...loading, paint: 'painting', panes: {main: pane('ready')}}
  const painted = {...painting, paint: 'painted'}
  assert.deepEqual(viewerMark(true, 'ok', loading), {mark: 'painting', renderer: 'Graph'})
  assert.deepEqual(viewerMark(true, 'ok', painting), {mark: 'painting', renderer: 'Graph'})
  assert.deepEqual(viewerMark(true, 'ok', painted), {mark: 'ready'})
  // Before the page shows the state, or while it extracts, it is busy, painted or not.
  assert.deepEqual(viewerMark(false, 'ok', painted), {mark: 'busy'})
  assert.deepEqual(viewerMark(true, 'extracting', painted), {mark: 'busy'})
  // A failed extraction, a missing trust or no renderer at all is shown as the page says it.
  assert.deepEqual(viewerMark(true, 'failed', loading), {mark: 'ready'})
  assert.deepEqual(viewerMark(true, 'ok', {...loading, renderer: undefined}), {mark: 'ready'})
  // Playing, the frames chase the playhead: a loaded renderer is ready.
  assert.deepEqual(viewerMark(true, 'ok', {...painting, playing: true}), {mark: 'ready'})
  assert.deepEqual(viewerMark(true, 'ok', {...loading, playing: true}), {mark: 'painting', renderer: 'Graph'})
  const stopped = {renderer, paint: 'failed', playing: false, panes: {main: {status: 'failed', message: 'out of memory'}}}
  assert.deepEqual(viewerMark(true, 'ok', stopped), {
    mark: 'failed',
    renderer: 'Graph',
    error: 'The Graph renderer stopped: out of memory',
  })
})
