// `visual-diff`: which renderers it draws, what it draws of each scenario, and how it reads the drawing script's result.
import assert from 'node:assert/strict'
import test from 'node:test'
import {visualFrames} from '../../../packages/renderers/harness/scripts/visual-frames.mjs'
import {cornerZones, nestedCornerNoiseLevels, onlyNestedCornerNoise} from '../../../packages/renderers/harness/scripts/nested-corners.mjs'
import {flaggedScenarios, lastJson, mergeRecheck, rendererWorkspaces, scenarioOf} from '../src/commands/visual-diff.ts'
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

const comparison = (perScenario: Record<string, number>, rest: Partial<Parameters<typeof mergeRecheck>[0]> = {}) => ({
  frames: Object.values(perScenario).reduce((sum, count) => sum + count, 0),
  perScenario,
  unchanged: 0,
  changed: [],
  noisy: [],
  added: [],
  removed: [],
  problems: [],
  ...rest,
})

test('a frame, an added frame or a problem flags its scenario for drawing again', () => {
  assert.equal(scenarioOf('api/long-operations/390-dark-pane-after.png'), 'api/long-operations')
  assert.equal(scenarioOf('base: graph/wide/1280-light-animated-0.png: timed out'), 'graph/wide')
  assert.equal(scenarioOf('head: database/shop at 390-dark: Target crashed'), 'database/shop')
  const first = comparison(
    {'api/ops': 4, 'graph/wide': 3, 'text-diff/a': 2},
    {
      changed: [{path: 'api/ops/390-dark-pane-after.png', pixels: 9}],
      added: ['graph/wide/1280-light-animated-0.png'],
      problems: ['base: graph/wide/1280-light-animated-0.png: timed out'],
    },
  )
  assert.deepEqual(flaggedScenarios(first), ['api/ops', 'graph/wide'])
})

test('a rechecked scenario is reported as it was drawn again; the others as first drawn', () => {
  const first = comparison(
    {'api/ops': 4, 'graph/wide': 3, 'text-diff/a': 2},
    {
      changed: [{path: 'api/ops/390-dark-pane-after.png', pixels: 9}],
      noisy: ['text-diff/a/1280-light-diff.png'],
      added: ['graph/wide/1280-light-animated-0.png'],
      problems: ['base: graph/wide/1280-light-animated-0.png: timed out'],
    },
  )
  const again = comparison({'api/ops': 4, 'graph/wide': 4}, {changed: [{path: 'graph/wide/390-dark-diff.png', pixels: 120}]})
  assert.deepEqual(mergeRecheck(first, again, ['api/ops', 'graph/wide']), {
    frames: 10,
    perScenario: {'text-diff/a': 2, 'api/ops': 4, 'graph/wide': 4},
    unchanged: 9,
    changed: [{path: 'graph/wide/390-dark-diff.png', pixels: 120}],
    noisy: ['text-diff/a/1280-light-diff.png'],
    added: [],
    removed: [],
    problems: [],
  })
})

// A nested example's stage as a capture recorded it (gallery/renderers/1280-dark-extraction.png), its corners rounded 6px.
const example = {x: 38, y: 607.25, width: 376, height: 320, radius: 6}

test("a nested frame's rounded corners may differ by a few levels between runs; anywhere else, or by more, is a change", () => {
  // The pixels three runs of main against itself differed in (gallery/renderers/1280-dark-extraction.png).
  const observed = [
    [39, 608, 1],
    [40, 608, 2],
    [411, 608, 2],
    [412, 609, 1],
    [39, 925, 1],
    [412, 925, 1],
  ] as const
  assert.ok(onlyNestedCornerNoise({changes: observed, complete: true}, [example], [example]))
  // Beyond the raster's own allowance, up to the corner's: 3 levels (as observed) and 4.
  assert.ok(
    onlyNestedCornerNoise(
      {
        changes: [
          [40, 608, 3],
          [411, 925, nestedCornerNoiseLevels],
        ],
        complete: true,
      },
      [example],
      [example],
    ),
  )
  // The corner square overlaps rows past the frame's fractional edge plus its radius (607.25 + 6), and before its foot
  // less its radius (927.25 − 6).
  assert.ok(
    onlyNestedCornerNoise(
      {
        changes: [
          [38, 613, 3],
          [38, 921, 3],
        ],
        complete: true,
      },
      [example],
      [example],
    ),
  )
  // More than the corner's noise, mid-edge, or a list cut short: a change.
  assert.ok(!onlyNestedCornerNoise({changes: [[40, 608, nestedCornerNoiseLevels + 1]], complete: true}, [example], [example]))
  assert.ok(!onlyNestedCornerNoise({changes: [[200, 608, 1]], complete: true}, [example], [example]))
  assert.ok(!onlyNestedCornerNoise({changes: observed, complete: false}, [example], [example]))
  // Nested frames that moved, or none recorded: a change.
  assert.ok(!onlyNestedCornerNoise({changes: observed, complete: true}, [{...example, y: 608.25}], [example]))
  assert.ok(!onlyNestedCornerNoise({changes: observed, complete: true}, [], []))
})

test("a rounded corner's zone covers every pixel its radius square touches, and a pixel more, at all four corners", () => {
  assert.deepEqual(cornerZones([{x: 10, y: 20, width: 100, height: 50, radius: 6}]), [
    {left: 9, top: 19, right: 17, bottom: 27},
    {left: 9, top: 63, right: 17, bottom: 71},
    {left: 103, top: 19, right: 111, bottom: 27},
    {left: 103, top: 63, right: 111, bottom: 71},
  ])
  // Fractional edges: each zone covers every pixel the corner's square touches.
  assert.deepEqual(cornerZones([{x: 38, y: 607.25, width: 376, height: 320, radius: 6}])[1], {left: 37, top: 920, right: 45, bottom: 929})
})
