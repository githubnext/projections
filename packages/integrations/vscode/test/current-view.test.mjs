// Unit tests of the agent's current view, loaded from source with Node's type stripping: what `current_view` says of
// the projection tab in front. What the other tools take from it is the CLI's (`tools/defaults`), replayed by
// `agent-views.test.mjs`.
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {currentViewText, noProjectionTab} from '../src/current-view/text.ts'
import {figureText} from '../src/current-view/page-text.ts'

const before = 'caf6ab7e0123456789abcdef0123456789abcdef'
const after = 'd698c1620123456789abcdef0123456789abcdef'

/** The CI pipeline tab of the user's report: Branch changes, where the Test job is removed. */
const ci = {
  inFront: true,
  folder: 'acme',
  projection: 'ci-jobs',
  title: 'CI pipeline',
  definitionFile: '.github/projections/ci-jobs/projection.json',
  parts: {extractor: 'github-actions-jobs', renderer: 'dag'},
  choice: {id: 'branch', name: 'Branch changes', detail: '2 commits'},
  pinned: false,
  before: {ref: before, commit: before, text: 'merge base with main · "Set up CI" · 3 days ago'},
  after: {ref: 'HEAD', commit: after, text: 'feature/ci · "Deploy after runtime policy checks" · just now'},
  definitionRevision: 'HEAD',
  page: {
    status: 'ok',
    compared: true,
    rows: 7,
    changes: {removed: 1, added: 5, unchanged: 1},
    items: [
      {id: 'job:test', label: 'Test', kind: 'job', status: 'removed'},
      {
        id: 'job:unit',
        label: 'Unit tests',
        kind: 'job',
        status: 'added',
        context: {items: [{id: 'job:setup', label: 'Setup', kind: 'job'}], total: 3, rules: ['needs']},
      },
      {id: 'job:build', label: 'Build', kind: 'job', status: 'unchanged'},
      {id: 'job:format', label: 'Format', kind: 'job', status: 'unchanged', correspondence: 'split'},
      {
        id: 'job:lint',
        label: 'Lint',
        kind: 'job',
        status: 'unchanged',
        correspondence: 'declared',
        context: {items: [{id: 'job:setup', label: 'Setup', kind: 'job'}], total: 1},
      },
    ],
    selection: {id: 'job:unit', label: 'Unit tests', kind: 'job', status: 'added'},
    figures: [{noun: {singular: 'job', plural: 'jobs'}, count: 7, added: 5, removed: 1, modified: 0}],
    mode: 'side-by-side',
    modes: ['diff', 'swipe', 'side-by-side', 'animated'],
    showAs: 'renderer',
    changesOnly: false,
  },
  others: ['Package dependencies'],
}

test('the current view names the projection, its choice and revisions, mode, counts, changes and selection', () => {
  const text = currentViewText(ci)
  assert.match(text, /^The projection tab in front is "CI pipeline" \(projection ci-jobs\) in acme\.$/mu)
  assert.match(
    text,
    /^Definition: \.github\/projections\/ci-jobs\/projection\.json; extractor \x60github-actions-jobs\x60, renderer \x60dag\x60, the default comparator\.$/mu,
  )
  assert.match(text, /^Showing: Branch changes \(2 commits\)\. Before caf6ab7e \(merge base with main/mu)
  assert.match(text, /→ After d698c162 \(feature\/ci/u)
  assert.match(text, new RegExp(`^Revisions: before ${before}, after ${after}\\.$`, 'mu'))
  assert.match(text, /^Mode: Side by side \(of Diff, Side by side, Animated, Swipe\)\.$/mu)
  assert.match(text, /^Summary bar: 7 jobs \(\+5 −1\)\.$/mu)
  assert.match(text, /^Changes: 1 removed, 5 added of 7 items\.$/mu)
  assert.match(text, /^- removed job Test \[job:test\]$/mu)
  // A rename is unchanged, but it is a change: listed with its context.
  assert.match(text, /^- unchanged \(declared\) job Lint \[job:lint\]\n {2}context: job Setup \[job:setup\]$/mu)
  // An identity change without context is listed too.
  assert.match(text, /^- unchanged \(split\) job Format \[job:format\]$/mu)
  assert.match(
    text,
    /^- added job Unit tests \[job:unit\]\n {2}context: job Setup \[job:setup\] and 2 more \(added by rule \x60needs\x60\)$/mu,
  )
  assert.doesNotMatch(text, /Build/u, 'unchanged items are only counted')
  assert.match(text, /^Selected: job Unit tests \[job:unit\], added\.$/mu)
  assert.match(text, /^Up to date\.$/mu)
  assert.match(text, /^Definition: the committed one\.$/mu)
  assert.match(text, /^Other projection tabs: Package dependencies\.$/mu)
})

test('a comparison without changes says what the page says the projection tracks', () => {
  const sentence = 'No workflow changes. Both revisions present the same items.'
  const text = currentViewText({...ci, page: {...ci.page, changes: {}, items: [], selection: undefined, noChanges: sentence}})
  assert.ok(text.includes(`\nChanges: none of 7 items.\n${sentence}\n`), text)
})

test('the current view says when the tab is out of date, uses edits, shows one revision or is hidden', () => {
  const stale = currentViewText({
    ...ci,
    inFront: false,
    pinned: true,
    edits: 'yours',
    stale: {why: 'working tree', tier: 'extraction', files: 2},
    page: undefined,
  })
  assert.match(stale, /^No projection tab is in front; the one shown last is "CI pipeline"/mu)
  assert.match(stale, /, pinned to this tab\./u)
  assert.match(stale, /^Out of date: working tree \(2 files changed since\)/mu)
  assert.match(stale, /uses the person's uncommitted edits/u)
  assert.match(stale, /page isn't loaded/u)
  assert.doesNotMatch(stale, /^Mode:/mu)
  const now = currentViewText({
    ...ci,
    choice: {id: 'now', name: 'Current state'},
    before: undefined,
    after: {ref: 'working-tree', text: 'Working tree · no uncommitted changes'},
    edits: 'committed',
    page: {status: 'extracting', figures: [{noun: {singular: 'job', plural: 'jobs'}, count: 1}]},
  })
  assert.match(
    now,
    /^Showing: Current state\. One revision, working-tree \(Working tree · no uncommitted changes\): nothing is compared\.$/mu,
  )
  assert.doesNotMatch(now, /^Revisions:/mu)
  assert.match(now, /^Status: extracting/mu)
  assert.match(now, /^Summary bar: 1 job\.$/mu)
  assert.match(now, /chose Show committed: this result applies the committed one/u)
  assert.match(noProjectionTab, /No projection tab is open/u)
  assert.equal(figureText({noun: {singular: 'step', plural: 'steps'}, count: 3, modified: 2}), '3 steps (~2)')
})

test('the current view says the notices the tab shows, such as a declared input missing before', () => {
  const notice = "`.github/workflows/ci.yml` doesn't exist at `caf6ab7e`, so its contents show as added."
  const text = currentViewText({...ci, page: {...ci.page, notices: [notice]}})
  assert.ok(text.includes(`\nNotice: ${notice}\n`), text)
  assert.doesNotMatch(currentViewText(ci), /^Notice:/mu)
})
