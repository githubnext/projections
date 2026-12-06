import {test} from 'node:test'
import assert from 'node:assert/strict'
import {createElement} from 'react'
import {renderToStaticMarkup} from 'react-dom/server'
import {
  rowViolations,
  subjectRows,
  useProjection,
  verificationAnnotations,
  verificationSentence,
  verificationStatus,
  verificationView,
  violationsFilter,
} from '../dist/index.js'
import {RawDetails, SummaryBar, VerificationPanel} from '../dist/ui/index.js'

const entity = id => ({id, kind: 'package', label: id})
const relationship = (id, from, to) => ({id, kind: 'depends-on', from, to})
const extraction = {
  protocolVersion: 0,
  schema: 'graph/v0',
  entities: ['ui', 'api', 'db', 'cache'].map(entity),
  relationships: [relationship('ui->db', 'ui', 'db'), relationship('api->db', 'api', 'db'), relationship('db->api', 'db', 'api')],
}
const subject = {mode: 'extraction', extraction}

const evidence = (entities, relationships = []) => ({entities, relationships})
const result = (rule, body, violations, extra = {}) => ({
  rule,
  description: `The ${rule} rule.`,
  body,
  level: 'required',
  outcome: violations.length ? 'violation' : 'pass',
  coverage: 'complete',
  selected: 4,
  violations,
  enforcement: violations.some(violation => !violation.exception) ? 'fail' : 'pass',
  excepted: violations.filter(violation => violation.exception).length,
  unexcepted: violations.filter(violation => !violation.exception).length,
  staleExceptions: [],
  looseExceptions: [],
  movedExceptions: [],
  pointer: '/rules/0',
  takesExceptions: true,
  ...extra,
})
const verification = {
  format: 'projections.verification',
  version: 0,
  projection: 'p',
  revision: null,
  extraction: {digest: null, inputs: {}, canonicalInputs: true, completenessDeclared: false},
  rules: {path: '.github/projections/p.rules.yaml', digest: 'sha256:0'},
  exceptions: {current: true, recordedWith: null, extractor: null},
  selectors: {},
  enforcement: 'fail',
  results: [
    result('ui-never-uses-db', 'never', [
      {from: 'ui', to: 'db', message: '`ui` depends on `db` (ui-never-uses-db).', evidence: evidence(['ui', 'db'], ['ui->db'])},
    ]),
    result('no-cycles', 'no-cycles', [
      {
        members: ['api', 'db'],
        message: '`api` and `db` form a cycle (no-cycles).',
        evidence: evidence(['api', 'db'], ['api->db', 'db->api']),
      },
    ]),
    result('cache-is-labelled', 'must', [
      {
        entity: 'cache',
        message: '`cache` has no owner (cache-is-labelled).',
        evidence: evidence(['cache']),
        exception: '/rules/2/exceptions/0',
        reason: 'The cache is shared.',
      },
    ]),
    result('owners-known', 'must', [], {outcome: 'inconclusive', coverage: 'partial', missing: ['data.owner'], enforcement: 'warn'}),
  ],
}

function probe(options = {}) {
  let controller
  function Probe() {
    controller = useProjection({subject, projection: {id: 'p', title: 'P'}, verification, ...options})
    return null
  }
  renderToStaticMarkup(createElement(Probe))
  return controller
}

test('a verification reads as violations by item, across several items, and rules not judged', () => {
  const view = verificationView(verification)
  assert.equal(view.violations, 2)
  assert.equal(view.excepted, 1)
  // A cycle through several entities belongs to no single item; the never violation is the relationship's.
  assert.deepEqual(
    view.documentViolations.map(violation => violation.rule),
    ['no-cycles'],
  )
  assert.deepEqual(view.unjudged, [
    {rule: 'owners-known', description: 'The owners-known rule.', outcome: 'inconclusive', enforcement: 'warn', missing: ['data.owner']},
  ])
  assert.equal(verificationStatus(view), '2 rule violations')
  assert.equal(verificationSentence(view), '2 rule violations, 1 excepted, 1 rule inconclusive.')
  const passing = verificationView({...verification, enforcement: 'pass', results: [verification.results[2]]})
  assert.equal(verificationStatus(passing), 'Rules pass')
  assert.equal(verificationSentence(passing), 'Every rule passes, with 1 excepted rule violation.')
})

test('violations mark every item their evidence names: unexcepted for attention, only excepted subtly', () => {
  const marks = Object.fromEntries(
    verificationAnnotations(verificationView(verification)).map(({target, ...mark}) => [
      `${target.kind}:${target.id}`,
      {...mark, side: target.side},
    ]),
  )
  assert.deepEqual(marks['entity:db'], {count: 2, label: '2 rule violations', tone: 'attention', side: 'after'})
  assert.deepEqual(marks['relationship:ui->db'], {count: 1, label: '1 rule violation', tone: 'attention', side: 'after'})
  assert.deepEqual(marks['entity:cache'], {count: 1, label: '1 excepted rule violation', tone: 'subtle', side: 'after'})
  const rows = subjectRows(subject)
  const db = rows.find(row => row.id === 'db')
  assert.deepEqual(
    rowViolations(verificationView(verification), db, subject).map(violation => violation.rule),
    ['ui-never-uses-db', 'no-cycles'],
  )
})

test('the controller merges the markers with the embedder’s, filters to violating items and lists an item’s rules', () => {
  const activated = []
  const controller = probe({
    annotations: [{target: {kind: 'entity', id: 'ui', side: 'after'}, count: 3, label: '3 comments'}],
    onAnnotationActivate: activation => activated.push(activation.rowId),
  })
  const marks = Object.fromEntries(controller.annotationMarks.map(mark => [mark.id, mark]))
  assert.deepEqual(marks.ui, {id: 'ui', count: 4, label: '3 comments, 1 rule violation', tone: 'attention'})
  assert.equal(marks.cache.tone, 'subtle')
  assert.deepEqual(controller.stage.annotations, controller.annotationMarks)
  // The embedder's own annotations stay its own.
  assert.equal(controller.annotationsFor('ui').length, 1)
  assert.deepEqual(controller.annotationsFor('db'), [])
  assert.deepEqual(controller.violatingRows.toSorted(), ['api', 'api->db', 'db', 'db->api', 'ui', 'ui->db'])
  assert.deepEqual(
    controller.violationsFor('cache').map(violation => [violation.rule, violation.excepted, violation.reason]),
    [['cache-is-labelled', true, 'The cache is shared.']],
  )
  // A marker only the verification drew selects its row without reporting an embedder annotation.
  controller.activateAnnotation('db')
  controller.activateAnnotation('ui')
  assert.deepEqual(activated, ['ui'])

  const filtered = probe({initialSummaryFilter: violationsFilter})
  assert.deepEqual(filtered.summaryFilter, violationsFilter)
  assert.deepEqual(
    filtered.visibleRows.map(row => row.id),
    ['ui', 'api', 'db', 'ui->db', 'api->db', 'db->api'],
  )
  assert.deepEqual(filtered.stage.filter.ids, ['ui', 'api', 'db', 'ui->db', 'api->db', 'db->api'])
  // Without a verification, the violations filter keeps every item.
  assert.equal(probe({verification: undefined, initialSummaryFilter: violationsFilter}).visibleRows.length, 7)
})

test('the summary bar counts the violations as a filter toggle, and the details and panel say the rules in words', () => {
  const controller = probe()
  const bar = renderToStaticMarkup(createElement(SummaryBar, {projection: controller}))
  assert.match(bar, /data-verification="fail"/u)
  assert.match(bar, /aria-pressed="false"[^>]*data-violations="2"[^>]*>.*?2 rule violations/u)
  assert.match(bar, /aria-label="Structural rules"/u)
  const details = renderToStaticMarkup(
    createElement(RawDetails, {projection: controller, row: controller.rows.find(row => row.id === 'cache')}),
  )
  assert.match(details, /Structural rules it breaks/u)
  assert.match(details, /data-rule="cache-is-labelled" data-excepted="true"/u)
  assert.match(details, /Excepted/u)
  assert.match(details, /Reason: The cache is shared\./u)
  const panel = renderToStaticMarkup(createElement(VerificationPanel, {verification: controller.verification}))
  assert.match(panel, /Structural rules: Fails/u)
  assert.match(panel, /Across several items.*data-rule="no-cycles"/u)
  assert.match(panel, /Not judged.*owners-known.*Inconclusive.*Not declared complete: <code[^>]*>data.owner<\/code>/u)
  const passing = probe({verification: {...verification, enforcement: 'pass', results: [verification.results[2]]}})
  const quiet = renderToStaticMarkup(createElement(SummaryBar, {projection: passing}))
  assert.doesNotMatch(quiet, /data-violations/u)
  assert.match(quiet, /aria-label="Structural rules: Rules pass"/u)
})
