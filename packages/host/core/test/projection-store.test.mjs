// The projection as a store without React (`createProjection`): its controller, its changes and reports, a new subject,
// controlled settings, the modes and controls a renderer declares.
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {createProjection, resolveHostMessages, scopeChoice, scopeHiddenShort, scopeHiddenText} from '../dist/index.js'

const noop = () => undefined

const extraction = entities => ({protocolVersion: 0, schema: 'graph/v0', entities, relationships: []})
const item = (id, label = id) => ({id, kind: 'service', label, data: {}})
const comparisonOf = (before, after, changes) => ({mode: 'comparison', before, after, comparison: {protocolVersion: 0, changes, steps: []}})
const modified = id => ({id, collection: 'entities', before: [id], after: [id], status: 'modified', correspondence: 'exact'})
const subject = comparisonOf(extraction([item('api'), item('web')]), extraction([item('api', 'API'), item('web')]), [modified('api')])
const renderer = {name: 'graph', title: 'Graph', handles: [], url: '/graph/index.html', source: 'builtin'}
const options = (change = {}) => ({subject, projection: {id: 'p', title: 'P'}, renderers: [renderer], ...change})
const capabilities = (change = {}) => ({protocolVersion: 1, ...change})
const ready = (change = {}) => ({
  status: 'ready',
  steps: [],
  rendererErrors: [],
  rejected: 0,
  controls: [],
  capabilities: capabilities(),
  ...change,
})

/** The renderer reports `pane` in every pane: the shown ones depend on the mode (side by side by default). */
const report = (snapshot, pane) => {
  for (const key of ['main', 'before', 'after']) snapshot().stage.onPaneState[key](pane)
}

/** A started store, counting the changes its listener hears. */
function started(change) {
  const store = createProjection(options(change))
  let heard = 0
  store.subscribe(() => heard++)
  store.start()
  return {store, heard: () => heard, snapshot: () => store.getSnapshot()}
}

test('the controller is a settled snapshot: the same object until something changes, and listeners hear each change', () => {
  const progress = []
  const {store, heard, snapshot} = started({onProgressChange: value => progress.push(value)})
  const first = snapshot()
  assert.equal(first.comparing, true)
  assert.equal(first.scope, 'changes')
  assert.equal(first.rendererStatus, 'loading')
  assert.deepEqual(progress, [1])
  assert.equal(store.getSnapshot(), first)
  const before = heard()
  first.setScope('all')
  assert.equal(snapshot().scope, 'all')
  assert.ok(heard() > before)
  assert.equal(snapshot().visibleRows.length, 2)
  store.stop()
})

test('the controller reports the medium the view is drawn for, interactive unless the host says static', () => {
  const interactive = started()
  assert.equal(interactive.snapshot().medium, 'interactive')
  interactive.store.stop()
  const drawn = started({medium: 'static'})
  assert.equal(drawn.snapshot().medium, 'static')
  // Nothing in a picture can be selected.
  assert.equal(drawn.snapshot().selectable, false)
  drawn.store.stop()
})

test('renderer reports reach the controller through the stage binding', () => {
  const statuses = []
  const {snapshot} = started({onRendererStatusChange: status => statuses.push(status)})
  report(snapshot, ready())
  assert.equal(snapshot().rendererStatus, 'ready')
  assert.deepEqual(statuses, ['loading', 'ready'])
  snapshot().hover('api')
  assert.equal(snapshot().hoveredId, 'api')
})

test('a new subject starts over: the selection clears and is reported, the hover goes', () => {
  const selected = []
  const {store, snapshot} = started({onSelectedIdChange: id => selected.push(id)})
  snapshot().select('api')
  snapshot().hover('web')
  assert.equal(snapshot().selectedRow?.label, 'API')
  const next = comparisonOf(extraction([item('db')]), extraction([item('db')]), [])
  store.update(options({subject: next, onSelectedIdChange: id => selected.push(id)}))
  assert.equal(snapshot().subject, next)
  assert.equal(snapshot().selectedId, null)
  assert.equal(snapshot().hoveredId, null)
  // Uncontrolled, a selection is told as it is asked for and as it is shown; a new subject's reset as it is shown.
  assert.deepEqual(selected, [null, 'api', 'api', null])
})

test('a controlled setting is requested, not changed, until the embedder changes it', () => {
  const asked = []
  const {store, snapshot} = started({changesOnly: true, onChangesOnlyChange: next => asked.push(next)})
  snapshot().setScope('all')
  assert.deepEqual(asked, [false])
  assert.equal(snapshot().scope, 'changes')
  store.update(options({changesOnly: false, onChangesOnlyChange: next => asked.push(next)}))
  assert.equal(snapshot().scope, 'all')
})

test('a renderer that ignores the Changes scope opens on All, and nothing is said to be hidden', () => {
  const {snapshot} = started()
  // Until the renderer is ready, the Changes scope is kept pending.
  assert.equal(snapshot().scope, 'changes')
  report(snapshot, ready({capabilities: capabilities({filter: true})}))
  const ignoring = snapshot()
  assert.equal(ignoring.changesScope, false)
  assert.equal(ignoring.scope, 'all')
  assert.equal(ignoring.changesOnly, false)
  assert.deepEqual(ignoring.scopeHidden, [])
  assert.equal(ignoring.scopeCounts.hidden, 0)
  assert.equal(ignoring.visibleRows.length, 2)

  const honoring = started()
  report(honoring.snapshot, ready({capabilities: capabilities({filter: true, changesScope: true})}))
  assert.equal(honoring.snapshot().changesScope, true)
  assert.equal(honoring.snapshot().scope, 'changes')
  assert.equal(honoring.snapshot().scopeCounts.hidden, 1)
})

test('what the renderer draws beyond the Changes scope, to place its changes, is not said to be hidden', () => {
  const {snapshot} = started()
  const honoring = capabilities({filter: true, changesScope: true})
  report(snapshot, ready({capabilities: honoring}))
  assert.deepEqual(
    snapshot().scopeHidden.map(hidden => hidden.count),
    [1],
  )
  // The renderer draws the unchanged `web` as context (a subset renderer's own, say): nothing is left out.
  report(snapshot, ready({capabilities: honoring, scopeContext: ['web', 'gone']}))
  assert.deepEqual(snapshot().scopeHidden, [])
  assert.equal(snapshot().scopeCounts.hidden, 0)
  // The host's own views list it too; the renderer, which draws it already, is sent the scope as it was.
  assert.deepEqual(
    snapshot().visibleRows.map(row => row.id),
    ['api', 'web'],
  )
  assert.deepEqual(snapshot().stage.filter.scope, ['api'])
  assert.equal(scopeHiddenShort(snapshot().scopeHidden), undefined)
  // In side by side, each pane's report counts: what only the before pane draws isn't hidden either.
  snapshot().stage.onPaneState.after(ready({capabilities: honoring, scopeContext: ['gone']}))
  assert.deepEqual(snapshot().scopeHidden, [])
  // A pane state without the report draws nothing beyond the scope.
  report(snapshot, ready({capabilities: honoring}))
  assert.equal(snapshot().scopeCounts.hidden, 1)
})

test("the bar's short words for what is hidden name its kind, or items when kinds mix; the tooltip names each", () => {
  const noun = (singular, plural) => ({singular, plural})
  assert.equal(scopeHiddenShort([{noun: noun('table', 'tables'), count: 57}]), '57 unchanged tables hidden')
  assert.equal(scopeHiddenShort([{noun: noun('project', 'projects'), count: 1}]), '1 unchanged project hidden')
  const mixed = [
    {noun: noun('condition filter', 'condition filters'), count: 3},
    {noun: noun('action executor', 'action executors'), count: 4},
  ]
  assert.equal(scopeHiddenShort(mixed), '7 unchanged items hidden')
  assert.equal(scopeHiddenText(mixed), 'Hiding 3 unchanged condition filters and 4 action executors')
  // A kind nothing names is written as written.
  assert.equal(scopeHiddenShort([{kind: 'table', count: 57}]), 'table (57) unchanged, hidden')
  assert.equal(
    scopeHiddenText([
      {kind: 'table', count: 57},
      {noun: noun('index', 'indexes'), kind: 'index', count: 2},
    ]),
    'Hiding unchanged table (57) and 2 indexes',
  )
  assert.equal(scopeHiddenShort([]), undefined)
})

test('the short words never say "hidden" twice: a noun that says it itself is counted as items', () => {
  const noun = (singular, plural) => ({singular, plural})
  assert.equal(scopeHiddenShort([{noun: noun('tool hidden', 'tools hidden'), count: 139}]), '139 unchanged items hidden')
  assert.equal(scopeHiddenShort([{noun: noun('hidden built-in tool', 'hidden built-in tools'), count: 19}]), '19 unchanged items hidden')
  assert.equal(
    scopeHiddenShort([
      {noun: noun('tool', 'tools'), count: 46},
      {noun: noun('hidden built-in tool', 'hidden built-in tools'), count: 19},
      {noun: noun('tool hidden', 'tools hidden'), count: 139},
    ]),
    '204 unchanged items hidden',
  )
  // A word that only contains it is the noun's own.
  assert.equal(scopeHiddenShort([{noun: noun('hiddenness check', 'hiddenness checks'), count: 2}]), '2 unchanged hiddenness checks hidden')
})

test("what the scope hides is the host's words, each kind's count agreeing with its noun, in a list of the viewer's language", () => {
  const noun = (singular, plural) => ({singular, plural})
  const three = [
    {noun: noun('table', 'tables'), count: 45},
    {noun: noun('column', 'columns'), count: 1380},
    {kind: 'index', count: 12},
  ]
  assert.equal(scopeHiddenText(three), 'Hiding 45 unchanged tables, 1,380 columns and index (12)')
  const polish = resolveHostMessages(undefined, {
    locale: 'pl',
    catalogs: {
      pl: {
        'scope.hiding': 'Ukryto {$things :kit:list}',
        'scope.hidden-count':
          '.input {$count :integer}\n.input {$position :string}\n.local $things = {$noun :kit:noun count=$count}\n.match $count\nfew {{{$count} niezmienione {$things}}}\n* {{{$count} niezmienionych {$things}}}',
        'scope.hidden-short-items': '.input {$count :integer}\n{{ukryto: {$count}}}',
        'scope.nothing-hidden-title': 'Nic nie ukryto ({$count :integer})',
      },
    },
  })
  const tabela = {singular: 'tabela', plural: 'tabele', forms: {one: 'tabela', few: 'tabele', many: 'tabel', other: 'tabeli'}, locale: 'pl'}
  const kolumna = {
    singular: 'kolumna',
    plural: 'kolumny',
    forms: {one: 'kolumna', few: 'kolumny', many: 'kolumn', other: 'kolumny'},
    locale: 'pl',
  }
  const hidden = [
    {noun: tabela, count: 3},
    {noun: kolumna, count: 5},
  ]
  assert.equal(scopeHiddenText(hidden, polish), 'Ukryto 3 niezmienione tabele i 5 niezmienionych kolumn')
  assert.equal(scopeHiddenShort(hidden, polish), 'ukryto: 8')
  assert.equal(
    scopeChoice({scope: 'changes', scopeCounts: {changes: 1200, all: 1200, noise: 0, hidden: 0}}).noteTitle,
    'Nothing hidden: every item is a change or gives one context (1,200)',
  )
  assert.equal(
    scopeChoice({scope: 'changes', scopeCounts: {changes: 4, all: 4, noise: 0, hidden: 0}}, polish).noteTitle,
    'Nic nie ukryto (4)',
  )
})

test('a chosen mode the ready renderer lacks becomes one it offers, and is reported', () => {
  const modes = []
  const {snapshot} = started({initialMode: 'diff', onModeChange: mode => modes.push(mode)})
  // Until the renderer says which modes it supports, the chosen one is kept.
  assert.equal(snapshot().mode, 'diff')
  snapshot().stage.onPaneState.main(ready({capabilities: capabilities({comparisonModes: ['animated', 'side-by-side']})}))
  assert.equal(snapshot().modesKnown, true)
  assert.notEqual(snapshot().mode, 'diff')
  assert.deepEqual(modes, [snapshot().mode])
})

test('the definition seeds the controls a renderer declares, once, with notices for what it lacks', () => {
  const zoom = {id: 'zoom', type: 'toggle', label: 'Zoom', default: false}
  const {snapshot} = started({presentation: {rendererOptions: {zoom: true, missing: 1}}})
  report(snapshot, ready({controls: [zoom]}))
  assert.equal(snapshot().controlValues.zoom, true)
  assert.equal(snapshot().notices.length, 1)
  snapshot().setControl('zoom', false)
  assert.equal(snapshot().controlValues.zoom, false)
  // The same declaration again seeds nothing.
  report(snapshot, ready({controls: [{...zoom}]}))
  assert.equal(snapshot().controlValues.zoom, false)
})

test("what a renderer doesn't offer is said once it has drawn, not from the controls it declares while it loads", () => {
  const zoom = {id: 'zoom', type: 'toggle', label: 'Zoom', default: false}
  const colorBy = {
    id: 'colorBy',
    type: 'choice',
    label: 'Color by',
    default: 'none',
    choices: [
      {value: 'none', label: 'None'},
      {value: 'kind', label: 'Kind'},
    ],
  }
  const {snapshot} = started({presentation: {rendererOptions: {zoom: true, colorBy: 'kind', missing: 1}}})
  // As it connects, the renderer declares only its static controls; once it has the document, the document's too.
  report(snapshot, ready({status: 'loading', controls: [zoom]}))
  assert.equal(snapshot().controlValues.zoom, true)
  assert.deepEqual(snapshot().notices, [])
  report(snapshot, ready({status: 'loading', controls: [zoom, colorBy]}))
  assert.equal(snapshot().controlValues.colorBy, 'kind')
  assert.deepEqual(snapshot().notices, [])
  // Drawn, it says only what its last declaration lacks.
  report(snapshot, ready({controls: [zoom, colorBy]}))
  assert.deepEqual(snapshot().notices, [
    `The projection definition sets "missing", which the Graph renderer doesn't offer; it was ignored.`,
  ])
})

test('graph metrics reach the frame before control declaration and survive changes without becoming controls', () => {
  const metrics = [{field: '/data/lines', unit: 'lines'}]
  const {snapshot} = started({presentation: {rendererOptions: {metrics, zoom: true}}})
  assert.deepEqual(snapshot().stage.options, {metrics})
  report(snapshot, ready({controls: [{id: 'zoom', type: 'toggle', label: 'Zoom', default: false}]}))
  assert.deepEqual(snapshot().controlValues, {zoom: true})
  assert.deepEqual(snapshot().notices, [])
  snapshot().setControl('zoom', false)
  assert.deepEqual(snapshot().stage.options, {metrics, zoom: false})
})

test('an action counts each run, so running it again is news to the renderer', () => {
  const run = []
  const action = {id: 'fit', type: 'action', label: 'Fit'}
  const {snapshot} = started({onAction: id => run.push(id)})
  report(snapshot, ready({controls: [action]}))
  snapshot().runAction('fit')
  const first = snapshot().stage.action
  snapshot().runAction('fit')
  assert.deepEqual(run, ['fit', 'fit'])
  assert.notEqual(snapshot().stage.action, first)
  assert.equal(snapshot().stage.action.sequence, 2)
  snapshot().runAction('missing')
  assert.equal(run.length, 2)
})

test('an action reaches listeners once, after its handlers, so they never see a half-done change', () => {
  const seen = []
  const asked = []
  const store = createProjection(options({onChangesOnlyChange: next => asked.push(next)}))
  store.start()
  store.subscribe(() => seen.push({scope: store.getSnapshot().scope, asked: asked.length}))
  store.getSnapshot().setScope('all')
  assert.deepEqual(seen, [{scope: 'all', asked: 1}])
  seen.length = 0
  // The pinned target and the selected row: two writes, one change.
  store.getSnapshot().selectTarget({kind: 'entity', id: 'api', side: 'after'})
  assert.equal(seen.length, 1)
  assert.deepEqual(store.getSnapshot().selection?.target, {kind: 'entity', id: 'api', side: 'after'})
})

test('a handler told of a selection reads it in the snapshot', () => {
  let read
  const store = createProjection(options({onSelectedIdChange: () => (read = store.getSnapshot().selectedId)}))
  store.start()
  store.getSnapshot().select('api')
  assert.equal(read, 'api')
})

test('a projection that never settles says so, and its snapshot still shows the state as it is', () => {
  const errors = []
  const original = globalThis.reportError
  globalThis.reportError = error => errors.push(error)
  try {
    // An embedder that answers every selection it is told of with the other row.
    const store = createProjection(
      options({onSelectionChange: selection => selection && store.getSnapshot().select(selection.rowId === 'api' ? 'web' : 'api')}),
    )
    store.start()
    store.getSnapshot().select('api')
    assert.equal(errors.length, 1)
    assert.match(errors[0].message, /didn't settle/u)
    assert.ok(['api', 'web'].includes(store.getSnapshot().selectedId))
  } finally {
    globalThis.reportError = original
  }
})

test('stopping while the first preferences are told stops watching them', () => {
  const removed = []
  const original = globalThis.window
  globalThis.window = {
    matchMedia: query => ({
      matches: true,
      addEventListener: noop,
      removeEventListener: () => removed.push(query),
    }),
  }
  try {
    const store = createProjection(options())
    store.subscribe(() => store.stop())
    store.start()
    assert.equal(removed.length, 2)
  } finally {
    globalThis.window = original
  }
})

test("catalogs a host edits in place still change the frame's words when it updates", () => {
  const definitionCatalogs = {en: {'/title': 'Workflows'}}
  const {store, snapshot} = started({definitionCatalogs})
  assert.equal(snapshot().stage.environment.messages.definition.en['/title'], 'Workflows')
  definitionCatalogs.en['/title'] = 'Pipelines'
  store.update(options({definitionCatalogs}))
  assert.equal(snapshot().stage.environment.messages.definition.en['/title'], 'Pipelines')
})

test("a view its options give a locale words in it, not the browser's: its frames are told it and get its catalogs", () => {
  const language = Object.getOwnPropertyDescriptor(globalThis, 'navigator')
  Object.defineProperty(globalThis, 'navigator', {value: {language: 'en-US'}, configurable: true})
  try {
    const definitionCatalogs = {de: {'/title': 'Dienste'}, fr: {'/title': 'Services'}}
    const {snapshot} = started({locale: 'de-CH', definitionCatalogs})
    const {environment, init} = snapshot().stage
    assert.equal(environment.locale, 'de-CH')
    assert.equal(init.locale, 'de-CH')
    assert.deepEqual(Object.keys(environment.messages.definition), ['de'])
    // Omitted, the browser's.
    assert.equal(started({definitionCatalogs}).snapshot().stage.environment.locale, 'en-US')
  } finally {
    if (language) Object.defineProperty(globalThis, 'navigator', language)
    else delete globalThis.navigator
  }
})

test("the Changes scope's notices say the definition's nouns in the viewer's language, and English beside English", () => {
  const language = Object.getOwnPropertyDescriptor(globalThis, 'navigator')
  Object.defineProperty(globalThis, 'navigator', {value: {language: 'pl'}, configurable: true})
  try {
    const services = {forms: {one: 'usługa', few: 'usługi', many: 'usług', other: 'usługi'}}
    const {snapshot} = started({definitionCatalogs: {pl: {'/presentation/kinds/service/noun': services}}})
    const noun = {singular: 'service', plural: 'services', definition: '/presentation/kinds/service/noun'}
    report(
      snapshot,
      ready({capabilities: capabilities({filter: true, changesScope: true}), summary: [{type: 'count', kind: 'service', count: 2, noun}]}),
    )
    const hidden = snapshot().scopeHidden
    assert.equal(hidden[0].count, 1)
    // A notice worded in English says the English noun; one worded in Polish, the definition's Polish one.
    assert.equal(scopeHiddenText(hidden), 'Hiding 1 unchanged service')
    const polish = resolveHostMessages(undefined, {
      locale: 'pl',
      catalogs: {
        pl: {
          'scope.hidden-count':
            '.input {$count :integer}\n.input {$position :string}\n.local $things = {$noun :kit:noun count=$count}\n.match $position\nfirst {{{$count} niezmieniona {$things}}}\n* {{{$count} {$things}}}',
        },
      },
    })
    assert.equal(scopeHiddenText(hidden, polish), 'Hiding 1 niezmieniona usługa')
  } finally {
    if (language) Object.defineProperty(globalThis, 'navigator', language)
    else delete globalThis.navigator
  }
})
