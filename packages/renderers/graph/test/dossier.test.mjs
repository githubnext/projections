import {test} from 'node:test'
import assert from 'node:assert/strict'
import {dossierBadges, dossierFacts, flags, reaches, runsIn} from '../node_modules/.cache/test/architecture/dossier.js'
import {dossierGraph} from '../node_modules/.cache/test/architecture/dossier-graph.js'
import {dossierControls, dossierOptions, sourceLine} from '../node_modules/.cache/test/architecture/dossier-controls.js'

const entity = (id, kind, data, evidence) => ({id, kind, label: id, ...(data ? {data} : {}), ...(evidence ? {evidence} : {})})
const relationship = (kind, from, to, data) => ({id: `${kind}:${from}->${to}`, kind, from, to, ...(data ? {data} : {})})

/**
 * A route and a background loop in front of a package: the route's handler calls `orders.place`, which calls
 * `orders.charge` and `orders.save` (which folds in `orders.encode`); `orders.save` writes the database and its path
 * crosses into Payments; the handler checks a flag.
 */
function flows() {
  const functions = ['api.placeOrder', 'orders.place', 'orders.charge', 'orders.save', 'jobs.retry']
  return {
    protocolVersion: 0,
    schema: 'architecture/v0',
    entities: [
      entity('route:POST /orders', 'route'),
      entity('background:retry', 'background'),
      entity('package:orders', 'package'),
      ...functions.map(id =>
        entity(id, 'function', id === 'orders.save' ? {folds: ['orders.encode']} : {}, [
          {kind: 'source', source: `internal/${id.split('.')[0]}/${id.split('.')[1]}.go`, location: {line: 12}},
        ]),
      ),
      entity('sink:database:sql', 'database'),
      entity('flag:checkout_v2', 'flag'),
      entity('boundary:payments:call', 'boundary', {system: 'Payments', write: false}),
    ],
    relationships: [
      ...functions.map(id => relationship('contains', 'package:orders', id)),
      relationship('calls', 'route:POST /orders', 'api.placeOrder'),
      relationship('calls', 'background:retry', 'jobs.retry'),
      relationship('calls', 'api.placeOrder', 'orders.place'),
      relationship('calls', 'jobs.retry', 'orders.place'),
      relationship('calls', 'orders.place', 'orders.charge'),
      relationship('calls', 'orders.place', 'orders.save'),
      relationship('writes', 'orders.save', 'sink:database:sql'),
      relationship('gated-by', 'api.placeOrder', 'flag:checkout_v2'),
      relationship('reaches', 'route:POST /orders', 'boundary:payments:call', {
        via: 'orders.charge',
        path: ['api.placeOrder', 'orders.place', 'orders.charge'],
      }),
      relationship('reaches', 'background:retry', 'boundary:payments:call', {
        via: 'orders.charge',
        path: ['jobs.retry', 'orders.place', 'orders.encode', 'orders.charge'],
      }),
    ],
  }
}

test('a component runs in the entry points its callers lead up to, nearest first', () => {
  const graph = dossierGraph(flows())
  assert.deepEqual([...graph.entryKinds].toSorted(), ['background', 'route'])
  assert.deepEqual(runsIn(graph, 'orders.charge'), [
    {id: 'background:retry', steps: 3},
    {id: 'route:POST /orders', steps: 3},
  ])
  assert.deepEqual(runsIn(graph, 'api.placeOrder'), [{id: 'route:POST /orders', steps: 1}])
})

test('a component reaches the boundaries reach paths cross and the stores its callees write, within so many calls', () => {
  const graph = dossierGraph(flows())
  // The path through a function folded into a card still names its cards; one with a label nothing leads to names none.
  assert.deepEqual(reaches(graph, 'orders.place', 5), [
    {system: 'Payments', calls: 2},
    {system: 'sink:database:sql', calls: 2},
  ])
  assert.deepEqual(reaches(graph, 'api.placeOrder', 2), [])
  assert.deepEqual(reaches(graph, 'api.placeOrder', 3), [
    {system: 'Payments', calls: 3},
    {system: 'sink:database:sql', calls: 3},
  ])
})

test("a component's flags are those it and its callers within so many calls check", () => {
  const graph = dossierGraph(flows())
  assert.deepEqual(flags(graph, 'orders.charge', 1), [])
  assert.deepEqual(flags(graph, 'orders.charge', 2), ['flag:checkout_v2'])
  assert.deepEqual(flags(graph, 'api.placeOrder', 0), ['flag:checkout_v2'])
})

test("each card's facts are captioned rows, and only components inside a boundary have them", () => {
  const graph = dossierGraph(flows())
  const options = {runsIn: true, reaches: true, reachCalls: 5, flags: true, flagCalls: 3}
  const noun = kind => (kind === 'background' ? {singular: 'background loop', plural: 'background loops'} : undefined)
  const text = badges => badges.map(badge => (typeof badge === 'string' ? badge : badge.text))
  const charge = graph.entities.get('orders.charge')
  assert.deepEqual(text(dossierBadges(graph, charge, options, noun)), [
    'Runs in',
    'background:retry',
    'background loop +1',
    'Reaches',
    'Payments',
    'Flags',
    'flag:checkout_v2',
  ])
  assert.deepEqual(text(dossierBadges(graph, graph.entities.get('orders.save'), {...options, reachCalls: 0}, noun)).slice(3, 5), [
    'Reaches',
    'nothing outside within 0 calls',
  ])
  assert.deepEqual(dossierBadges(graph, graph.entities.get('route:POST /orders'), options, noun), [])
  assert.deepEqual(dossierBadges(graph, charge, dossierOptions({}), noun), [])
})

test('the facts are offered when a revision can say them, off until asked for, and a card can name its source line', () => {
  const graph = dossierGraph(flows())
  const facts = dossierFacts([graph])
  assert.deepEqual(facts, {runsIn: true, reaches: true, flags: true})
  const controls = dossierControls(facts, true)
  assert.deepEqual(
    controls.map(control => control.id),
    ['source', 'runsIn', 'reaches', 'reachCalls', 'flags', 'flagCalls'],
  )
  assert.ok(controls.every(control => control.type === 'range' || control.default === false))
  assert.deepEqual(dossierControls(dossierFacts([dossierGraph({...flows(), relationships: []})]), false), [])
  assert.deepEqual(dossierOptions({runsIn: true, reachCalls: 40, flagCalls: 'x'}), {
    runsIn: true,
    reaches: false,
    reachCalls: 10,
    flags: false,
    flagCalls: 3,
  })
  assert.equal(sourceLine(graph.entities.get('orders.save')), 'save.go:12')
  assert.equal(sourceLine(graph.entities.get('flag:checkout_v2')), undefined)
})
