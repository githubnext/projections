import assert from 'node:assert/strict'
import test from 'node:test'
import {Flow, Graph, Namespace, Passes, type Node, type Pass} from '../src/decomposition.ts'
import {compose} from '../src/decomposition-testing.ts'
import {extraction} from '../src/extractor/result.ts'

test('named passes compose without mutating their source and report failures', async () => {
  const seen: string[] = []
  const pass = (name: string): Pass<object> => ({name, run: () => void seen.push(name)})
  const defaults = new Passes([pass('one'), pass('two')])
  const extended = defaults.before('two', pass('middle')).after('two', pass('last')).replace('one', pass('first')).without('last')
  await extended.run(new Flow({}, []))
  assert.deepEqual(seen, ['first', 'middle', 'two'])
  assert.deepEqual(
    defaults.passes.map(item => item.name),
    ['one', 'two'],
  )
  assert.throws(() => defaults.before('missing', pass('extra')), /missing.*one, two/u)
  assert.throws(() => defaults.after('one', pass('two')), /unique/u)
  await assert.rejects(
    new Passes([
      {
        name: 'broken',
        run: () => {
          throw new Error('reason')
        },
      },
    ]).run(new Flow({}, [])),
    error => {
      assert.ok(error instanceof Error)
      assert.equal(error.message, 'Pass "broken" failed')
      assert.ok(error.cause instanceof Error)
      assert.equal(error.cause.message, 'reason')
      return true
    },
  )
})

test('graph and entries enforce namespaces, object data and stable identity', () => {
  const graph = new Graph(['route'])
  assert.throws(() => graph.draw({id: 'route:x', kind: 'route', label: 'x'}), /reserved/u)
  assert.throws(() => graph.draw({id: 'no-colon', kind: 'x', label: 'x'}), /namespace/u)
  assert.throws(() => new Namespace('bad_prefix', []).id('x'), /namespace/u)
  assert.throws(() => new Namespace('widget', []).id(''), /nonempty/u)
  interface WidgetData {
    rank: number
  }
  const typed: Node<WidgetData> = {id: 'widget:b', kind: 'widget', label: 'B', data: {rank: 1}}
  graph.draw(typed)
  graph.draw({id: 'widget:a', kind: 'widget', label: 'A'})
  graph.draw({id: 'widget:b', kind: 'widget', label: 'ignored'})
  graph.connect({kind: 'uses', from: 'widget:a', to: 'widget:b', data: {enabled: true}})
  assert.deepEqual(
    graph.entities().map(item => item.label),
    ['A', 'B'],
  )
  assert.equal(graph.relationships()[0]?.id, 'uses:widget:a->widget:b')
  assert.throws(() => graph.draw({id: 'widget:c', kind: 'widget', label: 'C', data: {bad: Infinity}}), /finite/u)
  const flow = new Flow<object, string>({}, ['route'])
  const entry = flow.addEntry('widget', 'a', 'A', {}, ['step'])
  flow.addEntry('widget', 'a', 'ignored', {}, ['step', 'other'])
  flow.entry({id: 'route:a', kind: 'route', label: 'Route'}, ['handler'])
  assert.deepEqual(flow.entries()[0]?.steps, ['step', 'other'])
  Reflect.set(entry.steps, 0, 'changed')
  assert.deepEqual(entry.steps, ['step', 'other'])
  flow.finish()
  assert.deepEqual(
    flow.graph.entities().map(item => item.id),
    ['route:a', 'widget:a'],
  )
  assert.throws(() => flow.addEntry('widget', 'b', 'B', {}, []), /before reach/u)
  assert.throws(() => entry.run('late'), /after reach/u)
})

test('conformance checks preservation, endpoints, structure and determinism', async () => {
  const base = () => extraction({entities: [{id: 'route:a', kind: 'route', label: 'A'}]})
  const extend = () =>
    extraction({
      entities: [
        {id: 'route:a', kind: 'route', label: 'A'},
        {id: 'widget:b', kind: 'widget', label: 'B'},
      ],
      relationships: [{id: 'uses:route:a->widget:b', kind: 'uses', from: 'route:a', to: 'widget:b'}],
    })

  const result = await compose({builtIn: base, extend})
  assert.deepEqual(result.added, ['uses:route:a->widget:b', 'widget:b'])
  assert.equal(result.extraction.entities.length, 2)
  await assert.rejects(compose({builtIn: base, extend: () => extraction()}), /lost built-in item route:a/u)
  await assert.rejects(
    compose({builtIn: base, extend: () => extraction({entities: [{id: 'route:a', kind: 'route', label: 'changed'}]})}),
    /changed built-in item/u,
  )
  await assert.rejects(
    compose({
      builtIn: base,
      extend: () =>
        extraction({
          entities: [{id: 'route:a', kind: 'route', label: 'A'}],
          relationships: [{id: 'bad', kind: 'uses', from: 'route:a', to: 'missing'}],
        }),
    }),
    /endpoint/u,
  )
  let count = 0
  await assert.rejects(
    compose({
      builtIn: base,
      extend: () => extraction({entities: [{id: 'route:a', kind: 'route', label: 'A'}], metadata: {count: count++}}),
    }),
    /not deterministic/u,
  )
  await assert.rejects(
    compose({builtIn: base, extend: () => extraction({entities: [{id: 'route:a', kind: '', label: 'A'}]})}),
    /not well formed/u,
  )
  await assert.rejects(
    compose({
      builtIn: () => extraction({entities: [{id: 'route:a', kind: 'route', label: 'A', confidence: 'derived'}]}),
      extend: () => extraction({entities: [{id: 'route:a', kind: 'route', label: 'A', confidence: 'inferred'}]}),
    }),
    /changed built-in item/u,
  )
})

test('a library and an additive convention compose through the public primitives', async () => {
  type Facts = {readonly widgets: readonly string[]}
  const defaults = new Passes<Facts, string>([
    {name: 'routes', run: flow => void flow.entry({id: 'route:home', kind: 'route', label: 'Home'}, [])},
    {
      name: 'reach',
      run(flow) {
        flow.sealEntries()
        for (const entry of flow.entries()) {
          if (entry.kind === 'widget') flow.graph.connect({kind: 'links', from: entry.id, to: 'route:home'})
        }
      },
    },
  ])
  const widgets: Pass<Facts, string> = {
    name: 'widgets',
    run(flow) {
      for (const name of flow.analysis.widgets) flow.addEntry('widget', name, name, {}, [name])
    },
  }
  const run = async (passes: Passes<Facts, string>) => {
    const flow = new Flow<Facts, string>({widgets: ['alpha']}, ['route'])
    await passes.run(flow)
    return extraction({entities: flow.graph.entities(), relationships: flow.graph.relationships(), metadata: flow.metadata})
  }
  const result = await compose({builtIn: () => run(defaults), extend: () => run(defaults.before('reach', widgets))})
  assert.deepEqual(result.added, ['links:widget:alpha->route:home', 'widget:alpha'])
})
