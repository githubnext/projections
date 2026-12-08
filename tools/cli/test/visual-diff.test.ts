// `visual-diff`: which renderers it draws, what it draws of each scenario, and how it reads the drawing script's result.
import assert from 'node:assert/strict'
import test from 'node:test'
import {visualFrames} from '../../../packages/renderers/harness/scripts/visual-frames.mjs'
import {lastJson, rendererWorkspaces} from '../src/commands/visual-diff.ts'
import {workspaceRoot} from '../src/lib/repo.ts'

test('draws every renderer package with scenarios, and nothing else under packages/renderers', () => {
  const workspaces = rendererWorkspaces(workspaceRoot)
  assert.ok(workspaces.includes('packages/renderers/graph'))
  assert.ok(workspaces.includes('packages/renderers/database'))
  for (const support of ['kit', 'sdk', 'testing', 'harness']) assert.ok(!workspaces.includes(`packages/renderers/${support}`), support)
})

test('an extraction draws one frame', () => {
  assert.deepEqual(
    visualFrames('extraction', ['diff', 'animated']).map(frame => frame.name),
    ['extraction'],
  )
})

test('a comparison draws its diff, the animation at its start, middle and end, and both held panes', () => {
  const frames = visualFrames('comparison', ['diff', 'animated', 'side-by-side', 'swipe'])
  assert.deepEqual(
    frames.map(frame => frame.name),
    ['diff', 'animated-0', 'animated-0.5', 'animated-1', 'pane-before', 'pane-after'],
  )
  assert.deepEqual(
    frames.find(frame => frame.name === 'animated-0.5'),
    {
      name: 'animated-0.5',
      load: {progress: 0, comparisonMode: 'animated'},
      seek: 0.5,
    },
  )
  assert.deepEqual(frames.at(-1)?.load, {progress: 1, highlighting: 1, comparisonMode: 'side-by-side', pane: 'after'})
})

test('only the modes a renderer declares are drawn; swipe alone holds the panes', () => {
  assert.deepEqual(
    visualFrames('comparison', ['animated']).map(frame => frame.name),
    ['animated-0', 'animated-0.5', 'animated-1'],
  )
  assert.deepEqual(visualFrames('comparison', ['swipe']).at(0)?.load, {
    progress: 0,
    highlighting: 1,
    comparisonMode: 'swipe',
    pane: 'before',
  })
})

test("reads the drawing script's result from the last JSON line of its output", () => {
  const output = ['graph/a: 24 frames', '{"frames":1}', 'Done', '{"frames": 2, "changed": []}', ''].join('\n')
  assert.deepEqual(lastJson(output), {frames: 2, changed: []})
  assert.equal(lastJson('nothing here'), undefined)
})
