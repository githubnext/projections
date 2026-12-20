import {test} from 'node:test'
import assert from 'node:assert/strict'
import {comparisonModel, foldIdenticalChanges, identicalChangeGroups, identicalGroupMinimum} from '../dist/index.js'
import {compare} from './engine.mjs'

const graph = (entities, relationships = []) => ({protocolVersion: 0, schema: 'graph/v0', entities, relationships})
const item = (id, kind, data) => ({id, kind, label: id, ...(data ? {data} : {})})
const call = (from, to, data) => ({id: `${from}->${to}`, kind: 'calls', from, to, ...(data ? {data} : {})})
// The kit's own rule is for comparisons written before groups, so these models leave the comparison's groups out.
const withoutGroups = ({groups: _groups, ...comparison}) => comparison
const modelOf = async (before, after) => comparisonModel(before, after, withoutGroups(await compare(before, after)))
const members = groups => groups.map(group => group.changes.toSorted())

// Zach's middleware fixture: 40 routes gain the same call to `auth`, one gains a call to another middleware of the same
// kind, and two existing calls move to a 1,000 ms timeout from different starting values.
const routes = Array.from({length: 43}, (_, index) => `route-${String(index + 1).padStart(2, '0')}`)
const middleware = ['auth', 'rate-limit', 'timeout'].map(id => item(id, 'middleware'))
const routeItems = routes.map(id => item(id, 'route'))
const routesBefore = graph(
  [...routeItems, ...middleware],
  [call('route-41', 'timeout', {ms: 500}), call('route-42', 'timeout', {ms: 2000})],
)
const routesAfter = graph(
  [...routeItems, ...middleware],
  [
    ...routes.slice(0, 40).map(route => call(route, 'auth')),
    call('route-43', 'rate-limit'),
    call('route-41', 'timeout', {ms: 1000}),
    call('route-42', 'timeout', {ms: 1000}),
  ],
)

// The CI fixture (Fundamental Engine #1325's shape): five jobs gain only a 15-minute timeout, with `needs` among them;
// `e2e-extra` gains a 20-minute timeout and drops its matrix.
const jobs = ['lint', 'build', 'unit', 'e2e', 'docs']
const needs = (from, to) => ({id: `${from}:needs:${to}`, kind: 'needs', from, to})
const workflow = (timeout, extra) =>
  graph(
    [...jobs.map(id => item(id, 'job', {'runs-on': `${id}-runner`, ...timeout})), item('e2e-extra', 'job', extra)],
    [
      needs('build', 'lint'),
      needs('unit', 'build'),
      needs('e2e', 'build'),
      needs('e2e', 'unit'),
      needs('docs', 'build'),
      needs('docs', 'lint'),
      needs('unit', 'lint'),
      needs('e2e', 'lint'),
      needs('e2e-extra', 'e2e'),
      needs('e2e-extra', 'unit'),
    ],
  )
const ciBefore = workflow({}, {matrix: ['node-20', 'node-22']})
const ciAfter = workflow({'timeout-minutes': 15}, {'timeout-minutes': 20})

test('the same call added to 40 routes is one group; another middleware and timeouts from other values stay apart', async () => {
  const model = await modelOf(routesBefore, routesAfter)
  const groups = identicalChangeGroups(model)
  assert.deepEqual(members(groups), [routes.slice(0, 40).map(route => `${route}->auth`)])
  assert.equal(groups[0].id, 'pk-same:route-01->auth')
  // Every change is still in the comparison, grouped or not.
  const changed = model.relationships.filter(row => row.status !== 'unchanged').map(row => row.id)
  assert.equal(changed.length, 43)
  // Two timeouts moved to the same value from different ones never group, however few a group may hold.
  assert.deepEqual(members(identicalChangeGroups(model, {minimum: 2})), members(groups))
})

test('jobs that gained the same timeout group; one that changed differently stays its own, in either order', async () => {
  for (const [before, after] of [
    [ciBefore, ciAfter],
    [ciAfter, ciBefore],
  ]) {
    const groups = identicalChangeGroups(await modelOf(before, after))
    assert.deepEqual(members(groups), [jobs.toSorted()])
  }
})

test('fewer identical changes than the minimum never group, and items in different containers group apart', async () => {
  const few = jobs.slice(0, identicalGroupMinimum - 1)
  const fewModel = await modelOf(graph(few.map(id => item(id, 'job'))), graph(few.map(id => item(id, 'job', {'timeout-minutes': 15}))))
  assert.deepEqual(identicalChangeGroups(fewModel), [])
  // The same change in two containers: each container's members group on their own.
  const boxes = ['a', 'b']
  const inside = boxes.flatMap(box => jobs.map(job => `${box}.${job}`))
  const containers = data =>
    graph(
      [...boxes.map(box => item(box, 'workflow')), ...inside.map(id => item(id, 'job', data))],
      inside.map(id => ({id: `${id.split('.')[0]}>${id}`, kind: 'contains', from: id.split('.')[0], to: id})),
    )
  const boxed = identicalChangeGroups(await modelOf(containers(undefined), containers({'timeout-minutes': 15})))
  assert.deepEqual(
    members(boxed),
    boxes.map(box => jobs.map(job => `${box}.${job}`).toSorted()),
  )
})

test('an item that moves to another container never groups with ones that stay', async () => {
  const box = (id, contained) => contained.map(member => ({id: `${id}>${member}`, kind: 'contains', from: id, to: member}))
  const jobsIn = data => jobs.map(id => item(id, 'job', data))
  const before = graph([item('a', 'workflow'), item('b', 'workflow'), ...jobsIn()], box('a', jobs))
  // `docs` moves from `a` to `b` as every job gains the same timeout.
  const after = graph(
    [item('a', 'workflow'), item('b', 'workflow'), ...jobsIn({'timeout-minutes': 15})],
    [...box('a', jobs.slice(0, -1)), ...box('b', ['docs'])],
  )
  const groups = identicalChangeGroups(await modelOf(before, after))
  assert.deepEqual(members(groups), [jobs.slice(0, -1).toSorted()])
})

test("the comparison's groups are the kit's own, so a comparison written before groups draws the same", async () => {
  const containers = (box, data) =>
    graph(
      [item(box, 'workflow'), ...jobs.map(id => item(id, 'job', data))],
      jobs.map(id => ({id: `${box}>${id}`, kind: 'contains', from: box, to: id})),
    )
  for (const [before, after] of [
    [routesBefore, routesAfter],
    [routesAfter, routesBefore],
    [ciBefore, ciAfter],
    [containers('a'), containers('a', {'timeout-minutes': 15})],
  ]) {
    const comparison = await compare(before, after)
    const own = identicalChangeGroups(comparisonModel(before, after, withoutGroups(comparison)))
    const carried = comparisonModel(before, after, comparison).groups
    assert.ok(carried?.length, 'the comparison has groups')
    assert.deepEqual(new Set(carried.map(group => group.changes.join(','))), new Set(own.map(group => group.changes.join(','))))
    assert.ok(carried.every(group => group.id.startsWith('pk-same:')))
  }
})

test("a comparison's groups map onto the model's rows, a split's parts included, and win over the kit's rule", async () => {
  const services = ['api', 'web']
  const before = graph([...services.map(id => item(id, 'service')), ...['a', 'b', 'c', 'd'].map(id => item(id, 'route'))])
  const after = graph([
    ...services.flatMap(id => [1, 2].map(part => ({...item(`${id}-v${part}`, 'service'), previousIds: [id]}))),
    ...['a', 'b', 'c', 'd'].map(id => item(id, 'route', {auth: true})),
  ])
  const comparison = await compare(before, after)
  const groups = [{id: 'api-v1', changes: ['api-v1', 'web-v1'], summary: 'Split in two'}]
  const model = comparisonModel(before, after, {...comparison, groups})
  assert.deepEqual(model.groups, [{id: 'pk-same:api-v1', changes: ['api-v1', 'api-v2', 'web-v1', 'web-v2'], summary: 'Split in two'}])
  assert.deepEqual(identicalChangeGroups(model), model.groups)
  // No groups at all is the comparison's word too: the kit's rule finds none of its own.
  assert.deepEqual(identicalChangeGroups(comparisonModel(before, after, {...comparison, groups: []})), [])
  assert.deepEqual(members(identicalChangeGroups(comparisonModel(before, after, withoutGroups(comparison)))), [['a', 'b', 'c', 'd']])
})

test("a comparison's own groups win over the kit's rule, kept to the members the model draws", async () => {
  const model = await modelOf(routesBefore, routesAfter)
  const own = [{id: 'own', changes: ['route-41->timeout', 'route-42->timeout', 'gone'], summary: 'Timeouts set to 1 s'}]
  assert.deepEqual(identicalChangeGroups({...model, groups: own}), [{...own[0], changes: ['route-41->timeout', 'route-42->timeout']}])
})

test('a group of jobs folds into one card that counts them, keeps their shared change, and opens in place', async () => {
  const model = await modelOf(ciBefore, ciAfter)
  const groups = identicalChangeGroups(model)
  const nouns = {job: {singular: 'job', plural: 'jobs'}}
  const folded = foldIdenticalChanges(model, groups, {noun: kind => nouns[kind]})
  const [fold] = folded.folds.values()
  assert.equal(fold.label, '5 jobs modified')
  // Without declared words, the kind as written and the count: the kit never derives a plural.
  assert.equal([...foldIdenticalChanges(model, groups).folds.values()][0].label, 'job (5) modified')
  assert.equal(fold.status, 'modified')
  assert.deepEqual(fold.items.toSorted(), jobs.toSorted())
  // The card holds, in each revision, the field its members changed, and nothing that differs between them.
  const card = folded.model.entities.find(row => row.id === fold.id)
  assert.deepEqual(card.before.data, {count: 5})
  assert.deepEqual(card.after.data, {'timeout-minutes': 15, count: 5})
  // The jobs' `needs` among themselves are the card's; the two from `e2e-extra` are drawn once to the card.
  const drawn = new Set(folded.model.relationships.map(row => row.id))
  assert.ok(jobs.every(job => !folded.model.entities.some(row => row.id === job)))
  const among = ciAfter.relationships.map(row => row.id).filter(id => !id.startsWith('e2e-extra'))
  assert.ok(among.every(id => !drawn.has(id)))
  assert.deepEqual(
    folded.model.relationships.filter(row => row.after?.to === fold.id).map(row => [row.after.from, row.status]),
    [['e2e-extra', 'unchanged']],
  )
  assert.equal(folded.stands.get(fold.id).length, 5)
  // Open, every job and dependency line is drawn again, and the card stays as the way to fold them.
  const open = foldIdenticalChanges(model, groups, {open: new Set([fold.id]), noun: kind => nouns[kind]})
  assert.equal(open.folds.get(fold.id).label, 'Hide 5 modified jobs')
  assert.equal(foldIdenticalChanges(model, groups, {open: new Set([fold.id])}).folds.get(fold.id).label, 'Hide modified job (5)')
  assert.ok(jobs.every(job => open.model.entities.some(row => row.id === job)))
  assert.deepEqual(
    open.model.relationships
      .map(row => row.id)
      .filter(id => id.includes(':needs:'))
      .toSorted(),
    ciAfter.relationships.map(row => row.id).toSorted(),
  )
})

test('a group of calls folds the routes they come from into one neutral card, with one added link to the middleware', async () => {
  const model = await modelOf(routesBefore, routesAfter)
  const groups = identicalChangeGroups(model)
  const folded = foldIdenticalChanges(model, groups, {noun: kind => (kind === 'route' ? {singular: 'route', plural: 'routes'} : undefined)})
  const [fold] = folded.folds.values()
  assert.equal(fold.collection, 'relationships')
  assert.equal(fold.label, '40 routes')
  assert.equal([...foldIdenticalChanges(model, groups).folds.values()][0].label, 'route (40)')
  const card = folded.model.entities.find(row => row.id === fold.id)
  assert.equal(card.status, 'unchanged')
  const links = folded.model.relationships.filter(row => row.after?.from === fold.id)
  assert.deepEqual(
    links.map(row => [row.after.to, row.status]),
    [['auth', 'added']],
  )
  assert.equal(folded.stands.get(links[0].id).length, 40)
  // The changes outside the group are drawn on their own, with their routes.
  for (const id of ['route-41', 'route-42', 'route-43']) assert.ok(folded.model.entities.some(row => row.id === id))
  // Each grouped call, and each route, is presented by the card.
  assert.equal(fold.presents.length, 80)
})

test('a group whose other ends are drawn for anything else stays as it is', async () => {
  const before = graph([...routeItems.slice(0, 5), ...middleware], [])
  const after = graph(
    [...routeItems.slice(0, 5), ...middleware],
    [...routes.slice(0, 5).map(route => call(route, 'auth')), call('route-01', 'rate-limit')],
  )
  const model = await modelOf(before, after)
  const groups = identicalChangeGroups(model)
  assert.equal(groups.length, 1)
  assert.equal(foldIdenticalChanges(model, groups).folds.size, 0)
})

test('a group is drawn on its members own cards where a card would lose part of its change', async () => {
  // Four jobs renamed alike: a card's label is its count, so the shared change stays on the members' cards.
  const four = jobs.slice(0, 4)
  const labeled = label => four.map(id => ({...item(id, 'job'), label}))
  const relabeled = await modelOf(graph(labeled('Job')), graph(labeled('CI job')))
  const groups = identicalChangeGroups(relabeled)
  assert.equal(groups.length, 1)
  assert.equal(foldIdenticalChanges(relabeled, groups).folds.size, 0)
  // Four jobs gain the same timeout, and a `needs` between two of them is added: that change is the members' own.
  const timed = data => four.map(id => item(id, 'job', data))
  const linked = await modelOf(graph(timed()), graph(timed({'timeout-minutes': 15}), [needs('build', 'lint')]))
  assert.equal(foldIdenticalChanges(linked, identicalChangeGroups(linked)).folds.size, 0)
})

test('a group of calls that change alike keeps their shared change on its link, in each revision', async () => {
  const five = routes.slice(0, 5)
  const before = graph(
    [...routeItems.slice(0, 5), ...middleware],
    five.map(route => call(route, 'timeout', {ms: 500})),
  )
  const after = graph(
    [...routeItems.slice(0, 5), ...middleware],
    five.map(route => call(route, 'timeout', {ms: 1000})),
  )
  const model = await modelOf(before, after)
  const folded = foldIdenticalChanges(model, identicalChangeGroups(model))
  const [fold] = folded.folds.values()
  const link = folded.model.relationships.find(row => row.after?.from === fold.id)
  assert.equal(link.status, 'modified')
  assert.deepEqual([link.before.data, link.after.data], [{ms: 500}, {ms: 1000}])
})

test('changes alike to relationships of different kinds group apart', async () => {
  const tables = ['a', 'b', 'c', 'd'].map(id => item(id, 'service'))
  const reaches = (ms, kind) => tables.map(table => ({id: `${table.id}:${kind}`, kind, from: table.id, to: 'db', data: {ms}}))
  const model = await modelOf(
    graph([...tables, item('db', 'store')], [...reaches(500, 'reads'), ...reaches(500, 'writes')]),
    graph([...tables, item('db', 'store')], [...reaches(1000, 'reads'), ...reaches(1000, 'writes')]),
  )
  assert.deepEqual(members(identicalChangeGroups(model)), [
    ['a:reads', 'b:reads', 'c:reads', 'd:reads'],
    ['a:writes', 'b:writes', 'c:writes', 'd:writes'],
  ])
})

test('a container drawn joined to one of the other ends by more than containment keeps the group apart', async () => {
  const five = routes.slice(0, 5)
  const holds = five.map(route => ({id: `app>${route}`, kind: 'contains', from: 'app', to: route}))
  const entities = [item('app', 'service'), ...routeItems.slice(0, 5), ...middleware]
  // `app` also calls the first route: that route is drawn for something besides the group.
  const own = {id: 'app->route-01', kind: 'calls', from: 'app', to: 'route-01'}
  const model = await modelOf(graph(entities, [...holds, own]), graph(entities, [...holds, own, ...five.map(route => call(route, 'auth'))]))
  const groups = identicalChangeGroups(model)
  assert.equal(groups.length, 1)
  assert.equal(foldIdenticalChanges(model, groups).folds.size, 0)
})

test('the end a group shares stays its own card, and a group keeps what its calls share, confidence included', async () => {
  const callers = ['a', 'b', 'c', 'hub'].map(id => item(id, 'function'))
  const inferred = (from, to) => ({...call(from, to), confidence: 'inferred'})
  // `hub` calls itself too: it is the shared end, never among the cards folded.
  const selfModel = await modelOf(
    graph(callers),
    graph(
      callers,
      ['a', 'b', 'c', 'hub'].map(from => inferred(from, 'hub')),
    ),
  )
  assert.equal(foldIdenticalChanges(selfModel, identicalChangeGroups(selfModel)).folds.size, 0)
  const five = routes.slice(0, 5)
  const model = await modelOf(
    graph([...routeItems.slice(0, 5), ...middleware]),
    graph(
      [...routeItems.slice(0, 5), ...middleware],
      five.map(route => inferred(route, 'auth')),
    ),
  )
  const folded = foldIdenticalChanges(model, identicalChangeGroups(model))
  const [fold] = folded.folds.values()
  assert.equal(folded.model.relationships.find(row => row.after?.from === fold.id).after.confidence, 'inferred')
})

test('a group of changed containment is drawn on its members own cards', async () => {
  const five = routes.slice(0, 5)
  const entities = [item('app', 'service'), ...routeItems.slice(0, 5)]
  const model = await modelOf(
    graph(entities),
    graph(
      entities,
      five.map(route => ({id: `app>${route}`, kind: 'contains', from: 'app', to: route})),
    ),
  )
  assert.equal(foldIdenticalChanges(model, identicalChangeGroups(model)).folds.size, 0)
})

test("a member's relationship that kept its kind and ends but changed its identity keeps the group apart", async () => {
  const four = jobs.slice(0, 4)
  const timed = data => four.map(id => item(id, 'job', data))
  const renamed = {...needs('build', 'lint'), id: 'build-needs-lint', previousIds: ['build:needs:lint']}
  const model = await modelOf(graph(timed(), [needs('build', 'lint')]), graph(timed({'timeout-minutes': 15}), [renamed]))
  const groups = identicalChangeGroups(model)
  assert.equal(groups.length, 1)
  assert.equal(foldIdenticalChanges(model, groups).folds.size, 0)
})
