import {test} from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {createElement} from 'react'
import {renderToStaticMarkup} from 'react-dom/server'
import {InspectorBody} from '../dist/ui/app/inspector-body.js'
import {shownPresence, viewNotices} from '../dist/ui/app/projection-status.js'

const noop = () => undefined
const cases = JSON.parse(readFileSync(new URL('../../../schemas/fixtures/missing-input-notices.json', import.meta.url), 'utf8'))
const shared = id => cases.comparisons.find(item => item.id === id)

/** The Inspector's stage for a compared pair, with a view that draws only the banner and notices it is given. */
function stage({before, after}, viewer, subject = {mode: 'comparison', before: before.extraction, after: after.extraction}) {
  const notices = viewNotices({reported: [], shownBefore: before, shownAfter: after, viewer})
  const View = props => createElement('div', {className: 'view'}, props.banner, ...(props.notices ?? []))
  const pair = {
    subject,
    document: {...after, projection: {id: 'ci', title: 'v2-router workflow jobs', renderer: 'github-actions'}},
    outcome: {status: 'computing'},
    resolution: {renderer: undefined, notice: undefined},
    subjectLabels: {before: '2749e6e7', after: 'd0c4770e'},
    subjectRevisions: {},
  }
  return renderToStaticMarkup(
    createElement(InspectorBody, {
      error: null,
      onDismissError: noop,
      viewer,
      bare: viewer,
      invalid: [],
      failures: {sides: [], failedSides: [], projectionRows: {}, jobs: [], onRetry: undefined, setPanelRequest: noop},
      pair,
      chosen: true,
      Loading: () => null,
      presented: {View, showing: 'live', projection: 'ci', artifact: null, colorMode: 'light', notices, controllers: {set: noop}},
      empty: {},
    }),
  )
}

test('the viewer says a change adds or removes what the projection describes, though it shows no notice naming the file', () => {
  const added = shared('workflow-added')
  const viewer = stage(added, true)
  assert.match(viewer, /data-presence="added"/u)
  assert.match(viewer, /Added in this change/u)
  assert.match(viewer, /doesn(?:&#x27;|')t exist before this change, so everything in it shows as added/u)
  assert.doesNotMatch(viewer, /v2-router/u, 'the viewer names no files')
  const removed = stage(shared('workflow-removed'), true)
  assert.match(removed, /data-presence="removed"/u)
  assert.match(removed, /Removed in this change/u)
  // Present on both sides, the viewer says nothing of it.
  assert.doesNotMatch(stage(shared('nothing-missing'), true), /data-presence/u)
  // Elsewhere the notice says it, naming the file, and no line of its own repeats it.
  const inspector = stage(added, false)
  assert.match(inspector, /v2-router\.yml/u)
  assert.doesNotMatch(inspector, /data-presence/u)
})

test("the viewer's presence follows the pair the view shows, not one still computing", () => {
  // Reversing an added comparison: until the reversed one computes, the view still shows the added one.
  const added = shared('workflow-added')
  const {before, after} = added
  const shown = {mode: 'comparison', before: before.extraction, after: after.extraction}
  assert.equal(shownPresence(shown)?.change, 'added')
  // The stage's line reads the pair's subject, whatever documents the newly chosen pair has.
  const reversed = shared('workflow-removed')
  const computing = {...added, after: reversed.after, subject: shown}
  assert.match(stage(computing, true, shown), /Added in this change/u)
  assert.equal(shownPresence({mode: 'extraction', extraction: before.extraction})?.change, 'absent')
  assert.equal(shownPresence(undefined), undefined)
})
