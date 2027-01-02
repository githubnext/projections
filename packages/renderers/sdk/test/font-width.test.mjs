import assert from 'node:assert/strict'
import test from 'node:test'
import {bundledTextWidth} from '../dist/presentation.js'

test('a character the faces lack takes a fallback width: wide for an emoji or CJK, else the widest advance', () => {
  const style = {face: 'sans', size: 10}
  assert.equal(bundledTextWidth('🚀', style), 12.5)
  assert.equal(bundledTextWidth('漢', style), 12.5)
  // A keycap is one grapheme, measured once.
  assert.equal(bundledTextWidth('1️⃣', style), 12.5)
  assert.ok(bundledTextWidth('ก', style) > bundledTextWidth('i', style))
})
