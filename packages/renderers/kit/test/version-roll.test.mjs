import {test} from 'node:test'
import assert from 'node:assert/strict'
import {versionColumns, versionRoll, versionRollFrame, versionRollRuns, versionRollWindows} from '../dist/index.js'

/** Each column as `before/after`, a missing side as `_`. */
const shown = columns => columns.map(column => `${column.before ?? '_'}/${column.after ?? '_'}`).join(' ')
/** The text a frame reads, left to right, from the glyphs fully shown. */
const reads = glyphs =>
  glyphs
    .filter(glyph => glyph.opacity === 1)
    .toSorted((a, b) => b.center - a.center)
    .map(glyph => glyph.text)
    .join('')
const steps = Array.from({length: 101}, (_, index) => index / 100)

test('a version splits into major, dot, minor, dot and patch, lined up digit by digit', () => {
  const columns = versionColumns('5.107.2', '5.108.5')
  assert.equal(shown(columns), '5/5 ./. 1/1 0/0 7/8 ./. 2/5')
  // Each part rolls as one: the major, the minor after its dot, the patch after its dot (the range operator is part 0).
  assert.deepEqual(
    columns.map(column => column.part),
    [1, 2, 2, 2, 2, 3, 3],
  )
})

test('a number that gains a digit opens a column, and one that loses one closes it', () => {
  assert.equal(shown(versionColumns('1.9.0', '1.10.0')), '1/1 ./. _/1 9/0 ./. 0/0')
  assert.equal(shown(versionColumns('2.108.0', '2.99.0')), '2/2 ./. 1/_ 0/9 8/9 ./. 0/0')
  assert.equal(shown(versionColumns('9', '10')), '_/1 9/0')
  // A part only one revision has opens or closes whole, with its dot.
  assert.equal(shown(versionColumns('1.2', '1.2.3')), '1/1 ./. 2/2 _/. _/3')
})

test('prerelease and build suffixes line up token by token, and a range operator rolls on its own', () => {
  assert.equal(shown(versionColumns('1.0.0-beta.2', '1.0.0-beta.10')), '1/1 ./. 0/0 ./. 0/0 -/- b/b e/e t/t a/a ./. _/1 2/0')
  assert.equal(shown(versionColumns('1.0.0', '1.0.0-rc.1')), '1/1 ./. 0/0 ./. 0/0 _/- _/r _/c _/. _/1')
  assert.equal(shown(versionColumns('1.0.0-beta', '1.0.0-rc')), '1/1 ./. 0/0 ./. 0/0 -/- b/r e/c t/_ a/_')
  assert.equal(shown(versionColumns('^1.2.3', '~1.2.4')), '^/~ 1/1 ./. 2/2 ./. 3/4')
  // A section gained or lost never shifts the sections after it.
  assert.equal(shown(versionColumns('1.2-beta', '1.2.3-beta')), '1/1 ./. 2/2 _/. _/3 -/- b/b e/e t/t a/a')
  assert.equal(shown(versionColumns('1.0.0-rc+7', '1.0.0+7')), '1/1 ./. 0/0 ./. 0/0 -/_ r/_ c/_ +/+ 7/7')
  assert.equal(shown(versionColumns('1.2.3', 'v1.2.4+build.7')), '_/v 1/1 ./. 2/2 ./. 3/4 _/+ _/b _/u _/i _/l _/d _/. _/7')
})

test('the same value, or anything not a version, has no columns: it crossfades instead', () => {
  assert.equal(versionColumns('1.2.3', '1.2.3'), undefined)
  for (const [before, after] of [
    ['git:abc123', 'git:def456'],
    ['workspace:*', '1.2.3'],
    ['9K', '12K'],
    ['1.2.3', 'latest'],
    ['>=1.2 <2', '>=1.3 <2'],
  ]) {
    assert.equal(versionColumns(before, after), undefined, `${before} → ${after}`)
  }
})

test('changed parts roll in staggered windows centred in the step, left to right', () => {
  const windows = [...versionRollWindows(versionColumns('5.107.2', '5.108.5')).parts.values()]
  assert.equal(windows.length, 2)
  assert.ok(windows[0].start < windows[1].start, 'the minor starts before the patch')
  assert.ok(Math.abs(windows[0].end - windows[0].start - versionRoll.span) < 1e-9)
  assert.ok(Math.abs(windows[0].start - (1 - windows[1].end)) < 1e-9, 'centred')
  // However many parts change, the last ends within the step.
  const many = [...versionRollWindows(versionColumns('1.2.3.4.5.6.7.8', '2.3.4.5.6.7.8.9')).parts.values()]
  assert.ok(many.every(window => window.start >= 0 && window.end <= 1 + 1e-9))
})

test('a frame reads the old version at 0 and the new one at 1, each glyph where the plain text draws it', () => {
  const columns = versionColumns('2.108.0', '2.99.0')
  const start = versionRollFrame(columns, 0)
  assert.equal(reads(start), '2.108.0')
  assert.deepEqual(
    start.map(glyph => [glyph.center, glyph.rise]),
    [6.5, 5.5, 4.5, 3.5, 2.5, 1.5, 0.5].map(centre => [centre, 0]),
  )
  const end = versionRollFrame(columns, 1)
  assert.equal(reads(end), '2.99.0')
  assert.deepEqual(
    end.map(glyph => [glyph.center, glyph.rise]),
    [5.5, 4.5, 3.5, 2.5, 1.5, 0.5].map(centre => [centre, 0]),
  )
})

test('unchanged parts hold still and changed digits travel up, the same frames scrubbed either way', () => {
  const columns = versionColumns('5.107.2', '5.108.5')
  const frames = steps.map(progress => new Map(versionRollFrame(columns, progress).map(glyph => [glyph.key, glyph])))
  for (const frame of frames) {
    for (const key of ['0', '1', '2', '3', '5']) {
      assert.deepEqual(frame.get(key) && [frame.get(key).center, frame.get(key).rise, frame.get(key).opacity], [
        6 - Number(key) + 0.5,
        0,
        1,
      ])
    }
  }
  for (const key of ['4-before', '4-after', '6-before', '6-after']) {
    const rises = frames.map(frame => frame.get(key)?.rise).filter(rise => rise !== undefined)
    assert.ok(rises.length > 1, key)
    assert.ok(
      rises.every((rise, index) => index === 0 || rise <= rises[index - 1]),
      `${key} only rises`,
    )
    assert.ok(rises.every(rise => Math.abs(rise) <= versionRoll.rise))
  }
  // An old digit leaves above its baseline; a new one arrives from below.
  const middle = frames[50]
  assert.ok(middle.get('4-before').rise < 0 && middle.get('4-after').rise > 0)
  // Scrubbing back draws the same frames.
  const backwards = steps.toReversed().map(progress => versionRollFrame(columns, progress))
  assert.deepEqual(
    backwards.toReversed(),
    steps.map(progress => versionRollFrame(columns, progress)),
  )
})

test('a part that gains a digit opens room smoothly; the parts to its right hold still and those to its left slide', () => {
  const columns = versionColumns('1.9.0', '1.10.0')
  let last
  for (const progress of steps) {
    const glyphs = new Map(versionRollFrame(columns, progress).map(glyph => [glyph.key, glyph]))
    // The patch and its dot, right of the minor, never move.
    assert.equal(glyphs.get('5').center, 0.5)
    assert.equal(glyphs.get('5').centre, 0.5, 'the deprecated `centre` says the same')
    assert.equal(glyphs.get('4').center, 1.5)
    // The major moves left by one advance, from 4.5 to 5.5, never more than a small share of one between steps.
    const major = glyphs.get('0').center
    assert.ok(major >= 4.5 && major <= 5.5)
    if (last !== undefined) {
      assert.ok(major >= last, 'only left')
      assert.ok(major - last < 0.1, `no jump at ${progress}`)
    }
    last = major
  }
  assert.equal(last, 5.5)
})

test('room opens and closes with the roll, so parts that gain and lose a digit together move nothing sideways', () => {
  const columns = versionColumns('1.9.12', '1.10.0')
  assert.equal(shown(columns), '1/1 ./. _/1 9/0 ./. 1/_ 2/0')
  const {parts, room} = versionRollWindows(columns)
  const windows = [...parts.values()]
  assert.deepEqual([room.start, room.end], [windows[0].start, windows.at(-1).end], 'the slide runs with the roll')
  for (const progress of steps) {
    const glyphs = versionRollFrame(columns, progress)
    assert.equal(glyphs.find(glyph => glyph.key === '0').center, 5.5, `at ${progress}`)
    // Never wider than the wider version: its leftmost glyph's centre stays half an advance inside six characters.
    assert.ok(Math.max(...glyphs.map(glyph => glyph.center)) <= 5.5 + 1e-9)
  }
})

test('a glyph never reaches past the wider version, even where a leading digit is gained or lost', () => {
  for (const [before, after, widest] of [
    ['9.10.0', '10.1.0', 6],
    ['10.1', '9.10', 4],
    ['1.2', '1.2.3', 5],
  ]) {
    const columns = versionColumns(before, after)
    for (const progress of steps) {
      for (const glyph of versionRollFrame(columns, progress)) {
        assert.ok(glyph.center >= 0.5 && glyph.center <= widest - 0.5, `${before} → ${after} at ${progress}: ${glyph.center}`)
      }
    }
  }
})

test('the two runs are laid out as the plain text is, moving a character sideways only while room opens or closes', () => {
  const text = run => run.map(glyph => glyph.text).join('')
  // Nothing opens or closes: no character moves sideways, and the old run draws the held characters.
  const swapped = versionColumns('5.107.2', '5.108.5')
  for (const progress of steps) {
    const {before, after, shift} = versionRollRuns(swapped, progress)
    assert.deepEqual([text(before), text(after), shift], ['5.107.2', '5.108.5', 0])
    assert.ok([...before, ...after].every(glyph => glyph.dx === 0))
    assert.deepEqual(
      before.map(glyph => glyph.role),
      ['still', 'still', 'still', 'still', 'leaving', 'still', 'leaving'],
    )
    assert.ok(after.every(glyph => glyph.role !== 'still' && (glyph.role !== 'held' || glyph.opacity === 0)))
  }
  // A column opening: each character's place in the run plus its dx is its centre in the frame, and once the room has
  // opened nothing is moved.
  for (const [was, now] of [
    ['1.9.4', '1.10.4'],
    ['1.2.3', '1.2'],
    ['9.10.0', '10.1.0'],
  ]) {
    const columns = versionColumns(was, now)
    for (const progress of steps) {
      const {before, shift} = versionRollRuns(columns, progress)
      const frame = versionRollFrame(columns, progress)
      // The run ends at the version's right end, moved right by `shift`.
      const end = before.reduce((sum, glyph) => sum + glyph.dx + 1, 0)
      // The runs leave out a column with no room; the frame's glyphs are by column.
      const {room} = versionRollWindows(columns)
      const mix = progress <= room.start ? 0 : Math.min(1, (progress - room.start) / (room.end - room.start))
      const roomed = [...columns.entries()].filter(([, column]) => {
        if (column.before === undefined) return mix > 0
        return column.after !== undefined || mix < 1
      })
      let pen = 0
      before.forEach((glyph, at) => {
        const index = roomed[at][0]
        pen += glyph.dx
        const centre = end - (pen + 1 / 2) - shift
        const expected = frame.find(item => item.key === String(index) || item.key === `${index}-before` || item.key === `${index}-after`)
        // A column the frame draws nothing in yet (a part not started rolling into new room) has no centre to match.
        if (expected) assert.ok(Math.abs(centre - expected.center) < 1e-3, `${was} → ${now} at ${progress}, column ${index}`)
        pen += 1
      })
    }
    const {room} = versionRollWindows(columns)
    for (const progress of [room.end, 1]) {
      const {before, after, shift} = versionRollRuns(columns, progress)
      assert.ok(shift === 0 && [...before, ...after].every(glyph => glyph.dx === 0), `${was} → ${now} at ${progress}`)
    }
  }
})
