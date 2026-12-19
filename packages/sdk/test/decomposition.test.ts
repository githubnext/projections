import assert from 'node:assert/strict'
import test from 'node:test'
import {canonicalJson, Flow, Graph, Namespace, Passes, type Json, type Node, type Pass} from '../src/decomposition.ts'
import {compose} from '../src/decomposition-testing.ts'
import {extraction} from '../src/extractor/result.ts'
import {recordAnchor} from '../src/extractor/subject.ts'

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
  assert.throws(() => defaults.after('one', pass('two')), /the composition has two passes named/u)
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

test('pass descriptors snapshot their name and callback', async () => {
  const seen: string[] = []
  const mutable = {name: 'original', run: () => void seen.push('original')}
  const passes = new Passes([mutable])
  mutable.name = 'changed'
  mutable.run = () => void seen.push('changed')
  await passes.after('original', {name: 'next', run: () => void seen.push('next')}).run(new Flow({}, []))
  assert.deepEqual(seen, ['original', 'next'])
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

test('graph preserves getter-backed fields and rejects ambiguous identities', () => {
  class Widget {
    private readonly fields = {id: 'widget:a', kind: 'widget', label: 'A'}
    get id() {
      return this.fields.id
    }
    get kind() {
      return this.fields.kind
    }
    get label() {
      return this.fields.label
    }
  }
  class Link {
    private readonly fields = {id: 'link:one', kind: 'uses', from: 'widget:a', to: 'widget:b', label: 'parameter'}
    get id() {
      return this.fields.id
    }
    get kind() {
      return this.fields.kind
    }
    get from() {
      return this.fields.from
    }
    get to() {
      return this.fields.to
    }
    get label() {
      return this.fields.label
    }
  }
  const graph = new Graph([])
  graph.entity(new Widget())
  graph.connect(new Link())
  graph.connect({id: 'link:two', kind: 'uses', from: 'widget:a', to: 'widget:b'})
  assert.deepEqual(graph.entities()[0], {id: 'widget:a', kind: 'widget', label: 'A'})
  assert.equal(graph.relationships()[0]?.label, 'parameter')
  assert.equal(graph.relationships().length, 2)
  assert.throws(() => graph.connect({id: 'link:one', kind: 'uses', from: 'other', to: 'widget:b'}), /different endpoints/u)
  assert.throws(() => graph.entity({id: 'link:one', kind: 'widget', label: ''}), /share ID/u)
  assert.throws(() => graph.connect({id: 'widget:a', kind: 'uses', from: 'a', to: 'b'}), /share ID/u)
  graph.connect({kind: 'uses', from: 'a->b', to: 'c'})
  assert.throws(() => graph.connect({kind: 'uses', from: 'a', to: 'b->c'}), /different endpoints/u)
  const flow = new Flow({}, [])
  flow.entry(new Widget(), [])
  flow.finish()
  assert.deepEqual(flow.graph.entities()[0], {id: 'widget:a', kind: 'widget', label: 'A'})
})

test('canonical JSON rejects unpaired surrogates in values and keys', () => {
  assert.throws(() => canonicalJson('\ud800'), /unpaired surrogates/u)
  assert.throws(() => canonicalJson({'\udc00': true}), /unpaired surrogates/u)
  assert.equal(canonicalJson('😀'), '"😀"')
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
  await assert.rejects(
    compose({builtIn: base, extend: () => extraction({schema: 'dag/v0', entities: [{id: 'route:a', kind: 'route', label: 'A'}]})}),
    /changed the built-in schema/u,
  )
  const metadata = {nested: {count: 0}}
  await assert.rejects(
    compose({
      builtIn: base,
      extend: () => {
        metadata.nested.count++
        return extraction({entities: [{id: 'route:a', kind: 'route', label: 'A'}], metadata})
      },
    }),
    /not deterministic/u,
  )
})

test('a library and an additive convention compose through the public primitives', async () => {
  interface Facts {
    readonly widgets: readonly string[]
  }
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

test('conformance bounds depth from the document root', async () => {
  const document = (levels: number) => {
    const metadata: Record<string, Json> = {}
    let node = metadata
    for (let index = 0; index < levels; index++) {
      const child: Record<string, Json> = {}
      node.k = child
      node = child
    }
    return {protocolVersion: 0 as const, schema: 'graph/v0' as const, entities: [], relationships: [], metadata}
  }
  await compose({builtIn: () => document(49), extend: () => document(49)})
  await assert.rejects(compose({builtIn: () => document(50), extend: () => document(50)}), /nesting exceeds 50/u)
})

test('conformance rejects ambiguous previous IDs but allows same-collection splits', async () => {
  const base = () => extraction({entities: [{id: 'route:a', kind: 'route', label: 'A'}]})
  const extension = (previousIds: string[], relationshipPreviousIds?: string[]) =>
    extraction({
      entities: [
        {id: 'route:a', kind: 'route', label: 'A'},
        {id: 'widget:b', kind: 'widget', label: 'B', previousIds},
        {id: 'widget:c', kind: 'widget', label: 'C', previousIds: ['old']},
      ],
      relationships: [
        {
          id: 'link',
          kind: 'uses',
          from: 'widget:b',
          to: 'widget:c',
          ...(relationshipPreviousIds && {previousIds: relationshipPreviousIds}),
        },
      ],
    })
  await compose({builtIn: base, extend: () => extension(['old'])})
  await assert.rejects(compose({builtIn: base, extend: () => extension(['route:a'])}), /Ambiguous previous ID/u)
  await assert.rejects(compose({builtIn: base, extend: () => extension(['old'], ['old'])}), /Ambiguous previous ID/u)
})

test('conformance isolates asynchronous subject observations for each run', async () => {
  const run = (exists: boolean) => async () => {
    await Promise.resolve()
    recordAnchor(exists ? 'present' : 'missing', exists)
    await Promise.resolve()
    return extraction()
  }
  const [result, other] = await Promise.all([
    compose({builtIn: run(true), extend: run(false)}),
    compose({builtIn: run(false), extend: run(true)}),
  ])
  assert.equal(result.builtIn.presence, 'present')
  assert.equal(result.extraction.presence, 'absent')
  assert.deepEqual(result.extraction.missingInputs, ['missing'])
  assert.equal(other.builtIn.presence, 'absent')
  assert.equal(other.extraction.presence, 'present')
  assert.equal(other.extraction.missingInputs, undefined)
})

test('conformance predicates cannot mutate returned extraction items', async () => {
  const item = (rank: number) => extraction({entities: [{id: 'route:a', kind: 'route', label: 'A', data: {rank}}]})
  const result = await compose({
    builtIn: () => item(1),
    extend: () => item(2),
    equivalent: (before, after) => {
      if (before.data && after.data) {
        before.data.rank = 0
        after.data.rank = 0
      }
      return true
    },
  })
  assert.equal(result.builtIn.entities[0]?.data?.rank, 1)
  assert.equal(result.extraction.entities[0]?.data?.rank, 2)
})

test('conformance does not add process-wide subject state to callback results', async () => {
  recordAnchor('missing-widget', false)
  const document = {protocolVersion: 0 as const, schema: 'graph/v0' as const, entities: [], relationships: []}
  const result = await compose({builtIn: () => document, extend: () => document})
  assert.equal(result.extraction.missingInputs, undefined)
  assert.equal(result.extraction.presence, undefined)
})
