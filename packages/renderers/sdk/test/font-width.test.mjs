import assert from 'node:assert/strict'
import test from 'node:test'
import {bundledTextWidth} from '../dist/presentation.js'

test('a character the faces lack takes a fallback width: wide for an emoji or CJK, else the widest advance', () => {
  const style = {face: 'sans', size: 10}
  assert.equal(bundledTextWidth('🚀', style), 12.5)
  assert.equal(bundledTextWidth('漢', style), 12.5)
  // Wide beyond the common CJK blocks too: Tangut, archaic kana, Hangul Jamo extension A, a small form, a fullwidth letter.
  for (const character of ['\u{17000}', '\u{1B000}', '\uA960', '\uFE50', '\uFF21']) {
    assert.equal(bundledTextWidth(character, {face: 'mono', size: 10}), 12.5, character.codePointAt(0)?.toString(16))
  }
  // A keycap is one grapheme, measured once.
  assert.equal(bundledTextWidth('1️⃣', style), 12.5)
  assert.ok(bundledTextWidth('ก', style) > bundledTextWidth('i', style))
  // A flag is two regional indicators, one wide grapheme.
  assert.equal(bundledTextWidth('🇬🇧', style), 12.5)
})

test('a zero-width space or joiner takes no width, and an emoji joined by one stays one wide grapheme', () => {
  for (const face of ['sans', 'mono']) {
    const style = {face, size: 12}
    // Nothing is kerned across it.
    assert.equal(bundledTextWidth('order\u200Bservice', style), bundledTextWidth('order', style) + bundledTextWidth('service', style))
    assert.equal(bundledTextWidth('\u200B\u200C\u2060\u00AD', style), 0)
  }
  assert.equal(bundledTextWidth('👩\u200D💻', {face: 'sans', size: 10}), 12.5)
})

test('a decomposed accent measures as the composed character the face holds', () => {
  const style = {face: 'sans', size: 12}
  assert.equal(bundledTextWidth('Cafe\u0301', style), bundledTextWidth('Café', style))
})
