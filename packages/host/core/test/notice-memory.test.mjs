import {test} from 'node:test'
import assert from 'node:assert/strict'
import {dismissNoticeKinds, noticeKind, shelveNotices} from '../dist/index.js'

const saved = (before, after) =>
  `Compared saved extractions: before is ${before}.json (extracted from commit ${'3b7252bf9762'}), after is ${after}.json (extracted from commit 4bc72458a380).`

test('a notice keeps its kind when a run says it with another commit, file, path or count', () => {
  assert.equal(
    noticeKind('notices', saved('base', 'head')),
    noticeKind('notices', saved('a/b', 'c').replace('3b7252bf9762', '0123456789ab')),
  )
  assert.equal(
    noticeKind(
      'renderer',
      'The custom renderer .github/projections/a/renderer/dist is not available here. Showing the built-in graph renderer instead.',
    ),
    noticeKind(
      'renderer',
      'The custom renderer .github/projections/b/renderer/dist is not available here. Showing the built-in graph renderer instead.',
    ),
  )
  assert.equal(
    noticeKind(
      'attribution',
      "The extractor's configuration changed (`rewrite.yml`): these 52 changes may come from it rather than from the code.",
    ),
    noticeKind(
      'attribution',
      "The extractor's configuration changed (`other.yml`): these 3 changes may come from it rather than from the code.",
    ),
  )
})

test('notices that say something else, or in another band, are other kinds', () => {
  const text = 'The renderer "graph" is not available here. Showing the built-in table view.'
  assert.notEqual(noticeKind('renderer', text), noticeKind('notices', text))
  assert.notEqual(
    noticeKind('renderer', text),
    noticeKind('renderer', 'The renderer "graph" is not available here. Showing the built-in DAG renderer instead.'),
  )
})

test('dismissed notices leave the bands for About this projection, in the order the bands had them', () => {
  const notices = [
    {band: 'attribution', text: 'The extractor writes IDs differently: its changes may come from it rather than from the code.'},
    {band: 'renderer', text: 'The custom renderer r/dist is not available here.'},
    {band: 'notices', text: saved('base', 'head')},
  ]
  const dismissed = new Set([noticeKind('notices', saved('x', 'y')), noticeKind('attribution', notices[0].text)])
  const {shown, dismissed: gone} = shelveNotices(notices, dismissed)
  assert.deepEqual(shown, [notices[1]])
  assert.deepEqual(gone, [notices[0], notices[2]])
})

test('dismissals are kept in storage across pages, the latest few, and for the page alone where storage throws', () => {
  const items = new Map()
  globalThis.localStorage = {getItem: key => items.get(key) ?? null, setItem: (key, value) => items.set(key, value)}
  try {
    dismissNoticeKinds({key: 'kept', storage: 'local'}, ['notices:a'])
    dismissNoticeKinds({key: 'kept', storage: 'local'}, ['notices:b', 'notices:a'])
    assert.deepEqual(JSON.parse(items.get('projections:dismissed-notices:kept')), ['notices:b', 'notices:a'])
    // Another tab's dismissal, saved since this page read storage, is kept when this one dismisses.
    items.set('projections:dismissed-notices:kept', JSON.stringify(['notices:b', 'notices:a', 'notices:other-tab']))
    dismissNoticeKinds({key: 'kept', storage: 'local'}, ['notices:c'])
    assert.deepEqual(JSON.parse(items.get('projections:dismissed-notices:kept')), [
      'notices:b',
      'notices:a',
      'notices:other-tab',
      'notices:c',
    ])
    // With the history full, another tab's newer dismissals are kept and the oldest go first.
    const full = Array.from({length: 24}, (_, index) => `notices:full-${index}`)
    for (const kind of full) dismissNoticeKinds({key: 'full', storage: 'local'}, [kind])
    items.set('projections:dismissed-notices:full', JSON.stringify([...full.slice(1), 'notices:full-24']))
    dismissNoticeKinds({key: 'full', storage: 'local'}, ['notices:full-25'])
    assert.deepEqual(JSON.parse(items.get('projections:dismissed-notices:full')), [...full.slice(2), 'notices:full-24', 'notices:full-25'])
    for (let index = 0; index < 40; index++) dismissNoticeKinds({key: 'many', storage: 'local'}, [`notices:${index}`])
    const many = JSON.parse(items.get('projections:dismissed-notices:many'))
    assert.ok(many.length < 40 && many.at(-1) === 'notices:39', String(many.length))
    // A page-only memory never writes.
    dismissNoticeKinds({key: 'page', storage: 'page'}, ['notices:c'])
    assert.equal(items.has('projections:dismissed-notices:page'), false)
    globalThis.localStorage = {
      getItem: () => {
        throw new Error('sandboxed')
      },
      setItem: () => {
        throw new Error('sandboxed')
      },
    }
    assert.doesNotThrow(() => dismissNoticeKinds({key: 'sandboxed', storage: 'local'}, ['notices:d']))
  } finally {
    delete globalThis.localStorage
  }
})
