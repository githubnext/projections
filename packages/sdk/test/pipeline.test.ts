import assert from 'node:assert/strict'
import test from 'node:test'
import {checkedJson} from '../src/extractor/json.ts'
import {
  Context,
  ENTRIES_REACHED,
  Graph,
  guarantees,
  Namespace,
  Pipeline,
  stageNames,
  type Data,
  type GuaranteeName,
  type Node,
  type Stage,
  type StageName,
} from '../src/extractor/pipeline.ts'
import {compose} from '../src/extractor/testing.ts'
import {extraction} from '../src/extractor/result.ts'
import {recordAnchor} from '../src/extractor/subject.ts'

test('named stages compose without mutating their source and report failures', async () => {
  const seen: string[] = []
  const stage = (name: StageName): Stage<object> => ({name, run: () => void seen.push(name)})
  const defaults = new Pipeline([stage('x/one'), stage('x/two')])
  const extended = defaults
    .before('x/two', stage('x/middle'))
    .after('x/two', stage('x/last'))
    .replace('x/one', stage('x/first'))
    .without('x/last')
  await extended.run(new Context({}, []))
  assert.deepEqual(seen, ['x/first', 'x/middle', 'x/two'])
  assert.deepEqual(
    defaults.stages.map(item => item.name),
    ['x/one', 'x/two'],
  )
  assert.throws(() => defaults.before('x/missing', stage('x/extra')), /missing.*x\/one, x\/two/u)
  assert.throws(() => defaults.after('x/one', stage('x/two')), /the pipeline has two stages named/u)
  await assert.rejects(
    new Pipeline([
      {
        name: 'x/broken',
        run: () => {
          throw new Error('reason')
        },
      },
    ]).run(new Context({}, [])),
    error => {
      assert.ok(error instanceof Error)
      assert.equal(error.message, 'Stage "x/broken" failed')
      assert.ok(error.cause instanceof Error)
      assert.equal(error.cause.message, 'reason')
      return true
    },
  )
})

test('stage names are an extractor namespace and its own names, checked when made', () => {
  const names = stageNames('shop', {AUDIT: 'audit', SOFT_DELETE: 'soft-delete'})
  const audit: 'shop/audit' = names.AUDIT
  assert.equal(audit, 'shop/audit')
  assert.deepEqual(names, {AUDIT: 'shop/audit', SOFT_DELETE: 'shop/soft-delete'})
  assert.ok(Object.isFrozen(names))
  const keys: Record<string, string> = {}
  Object.defineProperty(keys, '__proto__', {value: 'audit', enumerable: true})
  assert.equal(Object.getOwnPropertyDescriptor(stageNames('shop', keys), '__proto__')?.value, 'shop/audit')
  assert.throws(() => stageNames('Shop', {AUDIT: 'audit'}), /Invalid stage namespace "Shop"/u)
  assert.throws(() => stageNames('shop', {AUDIT: 'audit trail'}), /Invalid stage name "audit trail" for AUDIT/u)
})

test('stage descriptors snapshot their name and callback', async () => {
  const seen: string[] = []
  const mutable: {name: StageName; run: () => void} = {name: 'x/original', run: () => void seen.push('original')}
  const pipeline = new Pipeline([mutable])
  mutable.name = 'x/changed'
  mutable.run = () => void seen.push('changed')
  await pipeline.after('x/original', {name: 'x/next', run: () => void seen.push('next')}).run(new Context({}, []))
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
  const context = new Context<object, string>({}, ['route'])
  const entry = context.addEntry('widget', 'a', 'A', {}, ['step'])
  context.addEntry('widget', 'a', 'ignored', {}, ['step', 'other'])
  context.entry({id: 'route:a', kind: 'route', label: 'Route'}, ['handler'])
  assert.deepEqual(context.entries()[0]?.steps, ['step', 'other'])
  Reflect.set(entry.steps, 0, 'changed')
  assert.deepEqual(entry.steps, ['step', 'other'])
  context.finish()
  assert.deepEqual(
    context.graph.entities().map(item => item.id),
    ['route:a', 'widget:a'],
  )
  assert.throws(() => context.addEntry('widget', 'b', 'B', {}, []), /before reach/u)
  assert.throws(() => entry.run('late'), /after reach/u)
})

test('a reach stage that declares it reaches the entries seals them for the stages after it', async () => {
  const pipeline = new Pipeline<null, string>([
    {name: 'shop/entries', run: context => void context.addEntry('widget', 'a', 'A', {}, ['a'])},
    {name: 'library/reach', gives: [ENTRIES_REACHED], run: () => undefined},
    {name: 'shop/late', run: context => void context.addEntry('widget', 'b', 'B', {}, [])},
  ])
  const context = new Context<null, string>(null, [])
  await assert.rejects(pipeline.run(context), (error: Error) => String(error.cause).includes('before reach'))
  assert.ok(context.has(ENTRIES_REACHED))
})

test('a stage that is an instance of a class keeps its methods and its this in place of another', async () => {
  class Marking {
    readonly name = 'shop/marking' as const
    readonly mark = 'marked'
    run(context: Context<string[]>): void {
      context.analysis.push(this.mark)
    }
  }
  const pipeline = new Pipeline<string[]>([{name: 'shop/plain', run: () => undefined}]).replace('shop/plain', new Marking())
  const context = new Context<string[]>([], [])
  await pipeline.run(context)
  assert.deepEqual(context.analysis, ['marked'])
})

test("a pipeline keeps a guarantee's check as it was when the pipeline was made", async () => {
  const guarantee: {name: GuaranteeName; check: () => boolean} = {name: 'x/guarantee/held', check: () => false}
  const pipeline = new Pipeline([{name: 'x/holds', gives: [guarantee], run: () => undefined}])
  guarantee.check = () => true
  await assert.rejects(pipeline.run(new Context({}, [])), {
    message: "\x60x/holds\x60 gives \x60x/guarantee/held\x60, which doesn't hold once it has run",
  })
})

test('a stage in place of another snapshots its callback, as a stage a pipeline is made with does', async () => {
  const seen: string[] = []
  const replacement: {name: StageName; run: () => void} = {name: 'x/replacement', run: () => void seen.push('original')}
  const pipeline = new Pipeline([{name: 'x/plain', run: () => undefined}]).replace('x/plain', replacement)
  replacement.run = () => void seen.push('changed')
  await pipeline.run(new Context({}, []))
  assert.deepEqual(seen, ['original'])
})

test("an extractor's guarantees are its name, /guarantee/ and theirs, and a name that isn't words fails", () => {
  assert.deepEqual(guarantees('prisma', {TABLES_READ: 'tables-read'}), {TABLES_READ: 'prisma/guarantee/tables-read'})
  assert.throws(
    () => guarantees('prisma', {TABLES: 'Tables'}),
    (error: Error) => error.message.endsWith('not \x60prisma\x60 and \x60Tables\x60'),
  )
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
  const context = new Context({}, [])
  context.entry(new Widget(), [])
  context.finish()
  assert.deepEqual(context.graph.entities()[0], {id: 'widget:a', kind: 'widget', label: 'A'})
})

test('graph keeps label formats and parts on entities and relationships', () => {
  const parts = [
    {text: 'Run ', format: 'text'},
    {text: 'x', format: 'code'},
  ] as const
  const graph = new Graph([])
  graph.entity({id: 'task:x', kind: 'task', label: 'x', labelFormat: 'text'})
  graph.entity({id: 'task:run-x', kind: 'task', label: 'Run x', labelParts: [...parts]})
  graph.connect({id: 'runs:format', kind: 'runs', from: 'task:x', to: 'task:run-x', label: 'runs', labelFormat: 'text'})
  graph.connect({id: 'runs:parts', kind: 'runs', from: 'task:x', to: 'task:run-x', label: 'Run x', labelParts: [...parts]})
  assert.deepEqual(graph.entities(), [
    {id: 'task:run-x', kind: 'task', label: 'Run x', labelParts: parts},
    {id: 'task:x', kind: 'task', label: 'x', labelFormat: 'text'},
  ])
  assert.deepEqual(graph.relationships(), [
    {id: 'runs:format', kind: 'runs', from: 'task:x', to: 'task:run-x', label: 'runs', labelFormat: 'text'},
    {id: 'runs:parts', kind: 'runs', from: 'task:x', to: 'task:run-x', label: 'Run x', labelParts: parts},
  ])
})

test('checked JSON rejects unpaired surrogates in values and keys', () => {
  assert.throws(() => checkedJson('\ud800'), /unpaired surrogates/u)
  assert.throws(() => checkedJson({'\udc00': true}), /unpaired surrogates/u)
  assert.equal(checkedJson('😀'), '"😀"')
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
  const defaults = new Pipeline<Facts, string>([
    {name: 'library/routes', run: context => void context.entry({id: 'route:home', kind: 'route', label: 'Home'}, [])},
    {
      name: 'library/reach',
      run(context) {
        context.sealEntries()
        for (const entry of context.entries()) {
          if (entry.kind === 'widget') context.graph.connect({kind: 'links', from: entry.id, to: 'route:home'})
        }
      },
    },
  ])
  const widgets: Stage<Facts, string> = {
    name: 'shop/widgets',
    run(context) {
      for (const name of context.analysis.widgets) context.addEntry('widget', name, name, {}, [name])
    },
  }
  const run = async (pipeline: Pipeline<Facts, string>) => {
    const context = new Context<Facts, string>({widgets: ['alpha']}, ['route'])
    await pipeline.run(context)
    return extraction({entities: context.graph.entities(), relationships: context.graph.relationships(), metadata: context.metadata})
  }
  const result = await compose({builtIn: () => run(defaults), extend: () => run(defaults.before('library/reach', widgets))})
  assert.deepEqual(result.added, ['links:widget:alpha->route:home', 'widget:alpha'])
})

test('conformance bounds depth from the document root', async () => {
  const document = (levels: number) => {
    const metadata: Data = {}
    let node = metadata
    for (let index = 0; index < levels; index++) {
      const child: Data = {}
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
