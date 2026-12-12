import {test} from 'node:test'
import assert from 'node:assert/strict'
import {stageFit} from '../dist/react/stage-fit.js'

// 400 × 300 content, 16 px of padding on every side: 32 px across and 32 px above and below together.
const size = {width: 400, height: 300}
const options = {padding: 16, maxScale: 1}
const down = 32

const cases = [
  {name: 'nothing is measured yet', measured: undefined, contentSized: false, expected: undefined},
  {
    name: 'content with no size',
    measured: {width: 432, height: 332},
    contentSized: false,
    size: {width: 0, height: 300},
    expected: undefined,
  },
  {
    name: 'a hidden frame (no width) keeps the content at its own size',
    measured: {width: 0, height: 332},
    contentSized: false,
    expected: {scale: 1, widthFirst: 1},
  },
  {
    name: "a content-sized host fits the width alone: the frame's height is what the renderer asks for",
    measured: {width: 232, height: 100},
    contentSized: true,
    expected: {scale: 0.5, widthFirst: 0.5},
  },
  {
    name: 'a stage no taller than its padding (an offscreen frame) fits the width, never collapsing the content',
    measured: {width: 232, height: down},
    contentSized: false,
    expected: {scale: 0.5, widthFirst: 0.5},
  },
  {
    name: 'a pixel past the padding the stage fits both ways',
    measured: {width: 232, height: down + 1},
    contentSized: false,
    expected: {scale: 1 / 300, widthFirst: 0.5},
  },
  {
    name: 'a measured stage fits both ways',
    measured: {width: 432, height: 182},
    contentSized: false,
    expected: {scale: 0.5, widthFirst: 1},
  },
]

for (const {name, measured, contentSized, expected, ...rest} of cases) {
  test(`the first fit: ${name}`, () => {
    assert.deepEqual(stageFit(rest.size ?? size, measured, contentSized, down, options), expected)
  })
}
