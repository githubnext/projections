import assert from 'node:assert/strict'
import ts from 'typescript'
import test, {type TestContext} from 'node:test'
import {
  analyze,
  type Api,
  type ApiStage,
  build,
  defaults,
  declarations,
  declare,
  drawMembers,
  exportsOf,
  exportsStage,
  members,
  printed as printStage,
  stripInternal as stripStage,
  tagsOf,
  TYPESCRIPT_PUBLIC_API,
} from '@githubnext/projections-sdk/extractors/typescript-public-api'
import {Revision, verdict} from './typescript-public-api/oracle.ts'
import {extract, scratch, writePackage, writeFiles, PACKAGE} from './typescript-public-api/package.ts'
import {realpathSync} from 'node:fs'
import {fileURLToPath} from 'node:url'

function config(stripInternal: boolean, strict = false) {
  return JSON.stringify({
    compilerOptions: {
      module: 'NodeNext',
      target: 'ES2022',
      strict,
      stripInternal,
      declaration: true,
      skipLibCheck: true,
      removeComments: true,
    },
    include: ['src'],
  })
}

test('a private return type remains structural unless it comes from a real declaration file', async t => {
  for (const type of ['string', 'number']) {
    for (const extension of ['ts', 'd.ts']) {
      const result = await extract(
        t,
        {
          'tsconfig.json': config(true),
          [`src/index.${extension}`]: `interface Internal { a: ${type} }\ndeclare function getShape(): Internal; export {getShape}`,
        },
        {entrypoints: {'.': `src/index.${extension}`}},
      )
      const shape = result.entities.find(entity => entity.label === 'getShape')
      assert.equal(shape?.data?.signature, extension === 'ts' ? `getShape(): { a: ${type} }` : 'getShape(): Internal')
    }
  }
})

test('a named export follows the checker value of its target barrel', async t => {
  const files = {
    'tsconfig.json': config(true),
    'src/index.ts': "export {Widget as W} from './barrel.js'",
    'src/a.ts': "export * from './b.js'; export * from './leaf.js'",
    'src/b.ts': "export * from './leaf.js'",
    'src/leaf.ts': 'export class Widget { static version = 1 }',
  }
  const type = "export type * from './a.js';"
  const value = "export * from './b.js';"
  const mixed = await extract(t, {...files, 'src/barrel.ts': type + value})
  assert.deepEqual(
    mixed.entities.map(e => e.data?.signature),
    ['type class W'],
  )
  assert.match(JSON.stringify(mixed.entities[0]?.data?.contract), /export type \*/u)
  const reversed = await extract(t, {...files, 'src/barrel.ts': value + type})
  assert.ok(reversed.entities.some(e => e.id.endsWith(':W:constructor')))
})

test('removed or replaced strip stages do not publish early; unrelated emit errors are scoped', async t => {
  const root = scratch(t, 'scope-')
  const files = writePackage(root, {
    'package.json': JSON.stringify({type: 'module', name: 'fixture', exports: './src/index.ts'}),
    'tsconfig.json': config(true),
    'src/index.ts': '/** @internal */\nexport const hidden = 1; export const visible = 2',
    'src/types.ts': 'interface Ctor {new(): {p:number}}; export declare const Local: Ctor',
    'src/helper.ts': "import {Local} from './types.js'; export class Sub extends Local {}",
  })
  const analysis = await analyze({
    extractor: 'typescript-public-api',
    files,
    toolchain: {checkout: realpathSync(fileURLToPath(new URL('../../..', import.meta.url)))},
    input: {
      protocolVersion: 0,
      projection: {id: 'api', definition: {id: 'api', extractor: 'typescript-public-api', renderer: 'api', inputs: {}}},
      repository: {root, mode: 'materialized', revision: {kind: 'commit', commit: 'fixture', ref: 'HEAD', dirty: false}},
      capabilities: {trusted: false, network: false},
    },
  })
  const name = TYPESCRIPT_PUBLIC_API.STRIP_INTERNAL
  const stage = stripStage()
  const wrapped = defaults()
    .before(name, {
      name: 'test/observe',
      run({analysis: api}) {
        assert.deepEqual(
          api.exports.map(item => item.name),
          ['hidden', 'visible'],
        )
      },
    })
    .replace(name, {name, run: context => stage.run(context)})
  assert.deepEqual(await build(analysis, wrapped), await build(analysis, defaults()))
  for (const pipeline of [defaults().without(name), defaults().replace(name, {name, run: () => undefined})]) {
    assert.deepEqual(
      (await build(analysis, pipeline)).entities.map(e => e.label),
      ['hidden', 'visible'],
    )
  }
  assert.deepEqual(
    (await build(analysis, defaults())).entities.map(e => e.label),
    ['visible'],
  )
})

test('removed source lines and removeComments do not erase evidence or review tags', async t => {
  const result = await extract(
    t,
    {
      'tsconfig.json': config(true),
      'src/index.ts': '/** @internal */\nexport const hidden=1\n/** @deprecated use next */\nexport function hello(){return 1}',
    },
    {
      afterStrip: {
        name: 'test/docs',
        run({analysis}) {
          const tags = analysis.declarations().flatMap(item => tagsOf(item.exported.symbol))
          assert.deepEqual(tags, [{name: 'deprecated', text: 'use next'}])
        },
      },
    },
  )
  assert.deepEqual(
    result.entities.map(e => e.label),
    ['hello'],
  )
  assert.deepEqual(result.entities[0]?.evidence, [{kind: 'typescript', source: 'src/index.ts', location: {line: 4, column: 1}}])
})

test('a type star reaching Widget first through a shared barrel gives TS1362, with or without a cycle', async t => {
  for (const strip of [false, true]) {
    for (const via of ['a', 'leaf']) {
      const files = {
        'tsconfig.json': config(strip),
        'src/a.ts': "export * from './b.js'; export * from './leaf.js'",
        'src/b.ts': `export * from './${via}.js'`,
        'src/leaf.ts': 'export class Widget { static version = 1 }',
      }
      const value = "export * from './b.js'"
      const mixed = await extract(t, {...files, 'src/index.ts': `export type * from './a.js'; ${value}`})
      assert.deepEqual(
        mixed.entities.map(e => e.id.split(':').at(-1)),
        ['Widget'],
      )
      assert.equal(mixed.entities[0]?.data?.signature, 'type class Widget')
      const control = await extract(t, {...files, 'src/index.ts': value})
      assert.ok(control.entities.some(e => e.id.endsWith(':Widget:constructor')))
      assert.ok(control.entities.some(e => e.id.endsWith(':Widget:static:version')))
    }
  }
})

test('a stripped binding exposes the star and a later stage can still remove inherited members', async t => {
  const result = await extract(
    t,
    {
      'tsconfig.json': config(true),
      'src/index.ts': "import {Base} from './barrel.js'; export class Sub extends Base {}",
      'src/barrel.ts': "/** @internal */\nexport class Base {static p = 1}\nexport * from './real.js'",
      'src/real.ts': 'export class Base {static p = "value"}',
    },
    {
      stage: {
        name: 'test/remove',
        run({analysis}) {
          const member = [...analysis.members()].find(m => m.entity.id.endsWith(':Sub:static:p'))
          assert.ok(member)
          // MEMBERS precedes STRIP_INTERNAL: remove the source member before it is rebound.
          assert.equal(member.entity.data?.signature, 'static p: number')
          analysis.remove(member.entity.id)
        },
      },
    },
  )
  assert.ok(!result.entities.some(e => e.id.endsWith(':Sub:static:p')))
})

test('declaration failures follow emitted imports and global augmentations, not function bodies', async t => {
  const helper =
    "import {Local} from './types.js'; function make(){let c;c=Local;return c}; export class Sub extends make(){};export function helper(){return 1}"
  const files = {
    'tsconfig.json': config(true, true),
    'src/types.ts': 'interface Ctor {new():{p:number}}; export declare const Local:Ctor',
    'src/helper.ts': helper,
  }
  const visible = await extract(t, {
    ...files,
    'src/index.ts': "import {helper} from './helper.js'; export function visible():number{return helper()}",
  })
  assert.deepEqual(
    visible.entities.map(e => e.label),
    ['visible'],
  )
  await assert.rejects(extract(t, {...files, 'src/index.ts': "export {Sub} from './helper.js'"}), /TS4020/u)
  await assert.rejects(
    extract(t, {
      ...files,
      'src/helper.ts': `${helper};declare global {interface GlobalCfg {\n/** @internal */\n secret:string;ok:boolean }}`,
      'src/index.ts': 'export declare function getCfg():GlobalCfg',
    }),
    /TS4020/u,
  )
})

test('default assignment follows its export path and prints only its own declarator', async t => {
  const files = {
    'tsconfig.json': config(true),
    'src/index.ts': "export {default as Foo,a} from './a.js'",
    'src/a.ts': 'export const a=1,b=2; export default a',
  }
  const result = await extract(t, files)
  const printed = (name: string) => JSON.stringify(result.entities.find(e => e.label === name)?.data?.contract)
  assert.match(printed('Foo'), /export default a;/u)
  assert.doesNotMatch(printed('Foo'), /b = 2/u)
  assert.doesNotMatch(printed('a'), /export default a;/u)
  const synthetic = await extract(t, {
    'tsconfig.json': config(true),
    'src/index.ts': "export {default as Foo} from './a.js'",
    'src/a.ts': 'export default {version:1}',
  })
  assert.match(JSON.stringify(synthetic.entities[0]?.data?.contract), /export default _default;/u)
})

async function replay(t: TestContext, sources: Record<string, string>, inputs: Record<string, string[]> = {}) {
  const root = scratch(t, 'replay-')
  const files = writePackage(root, {
    'package.json': JSON.stringify({type: 'module', name: 'fixture', exports: './src/index.ts'}),
    'tsconfig.json': config(true),
    ...sources,
  })
  return analyze({
    extractor: 'typescript-public-api',
    files,
    toolchain: {checkout: realpathSync(fileURLToPath(new URL('../../..', import.meta.url)))},
    input: {
      protocolVersion: 0,
      projection: {id: 'api', definition: {id: 'api', extractor: 'typescript-public-api', renderer: 'api', inputs}},
      repository: {root, mode: 'materialized', revision: {kind: 'commit', commit: 'fixture', ref: 'HEAD', dirty: false}},
      capabilities: {trusted: false, network: false},
    },
  })
}

test('pre-strip annotations never restore source facts over emitted facts', async t => {
  const api = await replay(t, {
    'src/index.ts':
      "import {Base} from './barrel.js'; export class Sub extends Base {}\nexport enum Mode { Public=1,\n/** @internal */\n Secret=2 }",
    'src/barrel.ts': "/** @internal */\nexport class Base {static p=1}\nexport * from './real.js'",
    'src/real.ts': "export class Base { static p='v' }",
  })
  const k = TYPESCRIPT_PUBLIC_API
  const annotation: ApiStage = {
    name: 'test/annotation',
    run({analysis}) {
      for (const entity of analysis.entities()) {
        const contract = entity.data?.contract
        if (contract !== null && typeof contract === 'object') Object.assign(contract, {reviewed: true})
      }
    },
  }
  const early = await build(api, defaults().after(k.MEMBERS, annotation))
  const late = await build(api, defaults().after(k.STRIP_INTERNAL, annotation))
  const emitted = await build(api, defaults().after(k.MEMBERS, printStage()))
  const p = early.entities.find(e => e.label === 'p')
  assert.equal(p?.data?.signature, 'static p: string')
  assert.doesNotMatch(JSON.stringify(p.data.contract), /"text":"number"/u)
  assert.match(JSON.stringify(p.data.contract), /"reviewed":true/u)
  const mode = emitted.entities.find(e => e.label === 'Mode')
  assert.match(JSON.stringify(mode?.data?.contract), /"printed"/u)
  assert.doesNotMatch(JSON.stringify(mode?.data?.contract), /Secret/u)
  assert.deepEqual(early.entities, late.entities)
})

test('public stage helpers replay only the requested draws', async t => {
  const api = await replay(t, {
    'src/index.ts': "import {Base} from './barrel.js'; export class Sub extends Base {}\nexport class C {prop=1}",
    'src/barrel.ts': "/** @internal */\nexport class Base {static p=1}\nexport * from './real.js'",
    'src/real.ts': "export class Base { static p='v' }",
  })
  const k = TYPESCRIPT_PUBLIC_API
  const expected = await build(api, defaults())
  assert.ok(expected.entities.some(e => e.data?.signature === 'static p: string'))
  const pipeline = defaults()
    .replace(k.EXPORTS, {
      name: k.EXPORTS,
      run({analysis}) {
        analysis.exports = exportsOf(analysis)
      },
    })
    .replace(k.DECLARATIONS, {
      name: k.DECLARATIONS,
      run({analysis}) {
        const surfaces = new Map<string, string>()
        for (const item of analysis.exports) declare(analysis, item, surfaces)
      },
    })
  assert.deepEqual(await build(api, pipeline), expected)
  const partial = await build(
    api,
    pipeline.replace(k.MEMBERS, {
      name: k.MEMBERS,
      run({analysis}) {
        for (const d of analysis.declarations()) if (d.entity.label === 'C') drawMembers(analysis, d.entity.id)
      },
    }),
  )
  assert.deepEqual(
    partial.entities.map(e => e.id),
    expected.entities.filter(e => !e.id.includes(':Sub:')).map(e => e.id),
  )
  assert.ok(partial.entities.some(e => e.label === 'prop'))
  assert.ok(partial.entities.some(e => e.id.endsWith(':C:constructor')))
})

test('a referencing project keeps the same public members when the emitting project is also selected', async t => {
  const sources = {
    'packages/core/package.json': JSON.stringify({name: 'core', type: 'module', exports: './src/index.ts'}),
    'packages/web/package.json': JSON.stringify({name: 'web', type: 'module', exports: './src/index.ts'}),
    'packages/core/tsconfig.json': JSON.stringify({compilerOptions: {composite: true, declaration: true, stripInternal: true}}),
    'packages/web/tsconfig.json': JSON.stringify({
      compilerOptions: {declaration: true, stripInternal: false},
      references: [{path: '../core'}],
    }),
    'packages/core/src/index.ts': 'export class Core {\n/** @internal */\n secret=1; ok=2 }',
    'packages/web/src/index.ts': "export {Core} from '../../core/src/index.js'",
  }
  for (const names of [['web'], ['core', 'web'], ['web', 'core']]) {
    const api = await replay(t, sources, {tsconfigs: names.map(name => `packages/${name}/tsconfig.json`)})
    const result = await build(api, defaults())
    assert.equal(result.entities.length, 3 * names.length)
    for (const name of names) {
      const id = `ts-api:${name}:.:Core`
      assert.deepEqual(
        result.entities.filter(e => e.id.startsWith(id)).map(e => e.id),
        [id, `${id}:constructor`, `${id}:instance:ok`],
      )
    }
  }
})

test('custom declaration selection distinguishes two sources for one export ID', async t => {
  const api = await replay(t, {
    'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': {import: './src/esm.ts', require: './src/cjs.ts'}}}),
    'src/esm.ts': 'export const Foo = 1',
    'src/cjs.ts': "export const Foo = 'cjs'",
  })
  const name = TYPESCRIPT_PUBLIC_API.DECLARATIONS
  await assert.rejects(build(api, defaults()), /Conflicting public exports/u)
  for (const file of ['esm.ts', 'cjs.ts']) {
    const result = await build(
      api,
      defaults().replace(name, {
        name,
        run({analysis}) {
          const surfaces = new Map<string, string>()
          for (const item of analysis.exports) if (item.entry.file.endsWith(file)) declare(analysis, item, surfaces)
        },
      }),
    )
    assert.deepEqual(
      result.entities.map(e => e.data?.signature),
      [file === 'esm.ts' ? 'Foo: 1' : 'Foo: "cjs"'],
    )
  }
})

test('enumerating a subset first does not resurrect a filtered export', async t => {
  const api = await replay(t, {
    'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': './src/index.ts', './b': './src/b.ts'}}),
    'src/index.ts': 'export const a=1',
    'src/b.ts': 'export const skip=2;export const keep=3',
  })
  const name = TYPESCRIPT_PUBLIC_API.EXPORTS
  for (const preliminary of [false, true]) {
    const result = await build(
      api,
      defaults().replace(name, {
        name,
        run({analysis}) {
          const entries = analysis.entries
          if (preliminary) {
            analysis.entries = entries.filter(e => e.subpath === '.')
            exportsOf(analysis)
            analysis.entries = entries
          }
          analysis.exports = exportsOf(analysis).filter(item => item.name !== 'skip')
        },
      }),
    )
    assert.deepEqual(
      result.entities.map(e => e.label),
      ['keep', 'a'],
    )
  }
})

test('conditional exports compare published surfaces only when strip actually runs', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const source = {
    'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': {import: './src/esm.ts', require: './src/cjs.ts'}}}),
    'src/shared.ts': "export const Foo = 'public'",
    'src/esm.ts': "/** @internal */\nexport const Foo=1\nexport * from './shared.js'",
    'src/cjs.ts': "export * from './shared.js'",
  }
  const api = await replay(t, source)
  const plain = await replay(t, {...source, 'src/esm.ts': source['src/cjs.ts']})
  assert.deepEqual((await build(api, defaults())).entities, (await build(plain, defaults())).entities)
  const conflict = /Conflicting public exports/u
  let calls = 0
  const observed = defaults()
    .without(k.STRIP_INTERNAL)
    .after(k.DECLARATIONS, {
      name: 'test/observe',
      run() {
        calls++
      },
    })
  const late = defaults().after(k.DECLARATIONS, {
    name: 'team/filter',
    run({analysis}) {
      analysis.exports = analysis.exports.slice(0, 1)
    },
  })
  const genuine = await replay(t, {...source, 'src/esm.ts': 'export const Foo=1'})
  await assert.rejects(build(genuine, late), conflict)
  assert.equal((await build(api, late)).entities.length, 1)
  const strip = stripStage()
  const forward = defaults()
    .without(k.STRIP_INTERNAL)
    .after(k.MEMBERS, {name: 'team/forward', run: ctx => strip.run(ctx)})
  assert.deepEqual(await build(api, forward), await build(api, defaults()))
  await assert.rejects(build(genuine, forward), conflict)
  await assert.rejects(
    build(
      api,
      defaults()
        .without(k.STRIP_INTERNAL)
        .after(k.MEMBERS, {name: 'team/forward', run: () => undefined}),
    ),
    conflict,
  )
  await assert.rejects(build(api, observed), conflict)
  assert.equal(calls, 0)
  for (const pipe of [
    defaults().without(k.STRIP_INTERNAL),
    defaults().replace(k.STRIP_INTERNAL, {name: k.STRIP_INTERNAL, run: () => undefined}),
  ]) {
    await assert.rejects(build(api, pipe), conflict)
  }
  for (const files of [{'src/cjs.ts': 'export const Foo=2'}, {'tsconfig.json': config(false)}]) {
    await assert.rejects(build(await replay(t, {...source, ...files}), defaults()), conflict)
  }
})

test('a forwarding callback cannot mask a pending conditional conflict', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const api = await replay(t, {
    'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': {import: './src/a.ts', require: './src/b.ts'}}}),
    'src/a.ts': 'export const Foo=1',
    'src/b.ts': 'export const Foo=2',
  })
  let calls = 0
  const broken: ApiStage = {
    name: 'team/broken',
    run() {
      calls++
      throw new Error('callback')
    },
  }
  const pipe = defaults().without(k.STRIP_INTERNAL).after(k.MEMBERS, broken)
  await assert.rejects(build(api, pipe), /Conflicting public exports/u)
  assert.equal(calls, 1)
  await assert.rejects(build(await replay(t, {'src/index.ts': 'export const Foo=1'}), pipe), /Stage "team\/broken" failed/u)
  assert.equal(calls, 2)
})

// These wrapper observations document the source-view limitation. Only direct
// strip or selection after strip promises a choice based on published bindings.
const subIds = ['ts-api:fixture:.%2Fsub:Sub', 'ts-api:fixture:.%2Fsub:Sub:constructor', 'ts-api:fixture:.%2Fsub:Sub:instance:x']

test('opaque selectors keep source choices when a sibling replaces the binding', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const strip = stripStage()
  const cases: [Record<string, string>, string[]][] = [
    [{'src/index.ts': '/** @internal */\nexport function Foo():void {}\nexport interface Foo {ok():void}'}, []],
    [
      {
        'src/index.ts': "/** @internal */\nexport {A as Foo} from './types.js';export * from './b.js'",
        'src/types.ts': 'export class A {a=1};export class B {b=2}',
        'src/b.ts': "export {B as Foo} from './types.js'",
      },
      ['class Foo', 'new (): B', 'b: number'],
    ],
    [
      {
        'src/index.ts':
          '/** @internal */\nexport function f(x:number):number\nexport function f(x:string):string\nexport function f(x:any){return x}',
      },
      ['f(x: string): string'],
    ],
  ]
  for (const [files, expected] of cases) {
    const api = await replay(t, files)
    const selector = defaults().replace(k.DECLARATIONS, {
      name: 'team/choose',
      run({analysis}) {
        const surfaces = new Map<string, string>()
        for (const item of analysis.exports) {
          const d = item.declaration
          if (
            d &&
            (item.name === 'f' ? !d.getFullText().includes('@internal') : ts.isFunctionDeclaration(d) || item.symbol?.name === 'B')
          ) {
            declare(analysis, item, surfaces)
          }
        }
      },
    })
    assert.deepEqual(
      (await build(api, selector)).entities.map(e => e.data?.signature),
      expected,
    )
    assert.deepEqual(
      (await build(api, selector.replace(k.STRIP_INTERNAL, {name: 'team/strip', run: ctx => strip.run(ctx)}))).entities.map(e => e.id),
      expected.length === 0 ? ['ts-api:fixture:.:Foo', 'ts-api:fixture:.:Foo:instance:ok'] : [],
    )
  }
})

test('a removal only withdraws IDs the source pass saw', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const api = await replay(t, {
    'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': './src/index.ts', './*': './src/*.ts'}}),
    'src/index.ts': "/** @internal */\nexport {Sub} from './sub.js'",
    'src/sub.ts': 'export class Sub {x=1}',
  })
  const original = declarations()
  const pipe = defaults().replace(k.DECLARATIONS, {
    name: 'team/root',
    async run(ctx) {
      await original.run(ctx)
      for (const d of ctx.analysis.declarations()) if (d.exported.entry.subpath !== '.') ctx.analysis.remove(d.entity.id)
    },
  })
  assert.deepEqual((await build(api, pipe)).entities, [])
  const strip = stripStage()
  assert.deepEqual(
    (await build(api, pipe.replace(k.STRIP_INTERNAL, {name: 'team/wrap', run: ctx => strip.run(ctx)}))).entities.map(e => e.id),
    subIds,
  )
})

test('delegated selection preserves a wildcard promoted before declaration emit', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const api = await replay(t, {
    'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': './src/index.ts', './*': './src/*.ts'}}),
    'src/index.ts': "export {Sub} from './sub.js'",
    'src/sub.ts': 'export class Sub {x=1}',
  })
  const original = declarations()
  const strip = stripStage()
  const pipe = defaults().replace(k.DECLARATIONS, {name: 'team/all', run: ctx => original.run(ctx)})
  const filtered = pipe.after(k.EXPORTS, {
    name: 'team/drop',
    run({analysis}) {
      analysis.exports = analysis.exports.filter(item => item.entry.subpath !== '.')
    },
  })
  for (const selection of [pipe, filtered]) {
    const expected = await build(api, selection)
    assert.equal(expected.entities.length, 3)
    assert.deepEqual(await build(api, selection.replace(k.STRIP_INTERNAL, {name: 'team/wrap', run: ctx => strip.run(ctx)})), expected)
  }
})

test('custom selectors see the effective wildcard reporter before they filter or draw', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const api = await replay(t, {
    'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': './src/index.ts', './*': './src/*.ts'}}),
    'src/index.ts': "export {Sub} from './sub.js'",
    'src/sub.ts': 'export class Sub {x=1}',
  })
  const pipe = defaults().after(k.EXPORTS, {
    name: 'team/drop',
    run({analysis}) {
      analysis.exports = analysis.exports.filter(item => item.entry.subpath !== '.')
    },
  })
  const filtered = pipe.before(k.DECLARATIONS, {
    name: 'team/filter',
    run({analysis}) {
      analysis.exports = analysis.exports.filter(item => item.reported && item.name === 'Sub')
    },
  })
  assert.equal((await build(api, filtered)).entities.length, 3)
  for (const [mode, count] of Object.entries({filter: 3, manual: 6, onlyIndex: 3, skip: 0})) {
    const select: ApiStage = {
      name: 'team/select',
      run(ctx) {
        const {analysis} = ctx
        if (mode === 'manual' || mode === 'onlyIndex') {
          const surfaces = new Map<string, string>()
          for (const item of analysis.exports) {
            declare(analysis, {...item, reported: mode === 'manual' || item.entry.subpath === './index'}, surfaces)
          }
          return
        }
        analysis.exports = analysis.exports.filter(item => item.reported && item.name === (mode === 'skip' ? 'Other' : 'Sub'))
        return declarations().run(ctx)
      },
    }
    const selection = pipe.replace(k.DECLARATIONS, select)
    const expected = await build(api, selection)
    assert.equal(expected.entities.length, count)
    if (mode === 'onlyIndex') assert.ok(expected.entities.every(entity => entity.id.includes(':.%2Findex:')))
    const stage = stripStage()
    const wrapped = selection.replace(k.STRIP_INTERNAL, {name: 'team/wrap', run: ctx => stage.run(ctx)})
    assert.deepEqual(await build(api, wrapped), expected)
    assert.deepEqual(await build(api, wrapped.without(select.name).after('team/drop', select)), expected)
  }
})

test('a new route through a default assignment is not the original class export', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  for (const direct of [true, false]) {
    const api = await replay(t, {
      'src/other.ts': 'export class C {a=1}',
      'src/a.ts': "import * as ns from './other.js'; export default ns.C",
      'src/b.ts': "export {default as target} from './a.js'",
      'src/index.ts': `export * from './b.js'${direct ? "\n/** @internal */\nexport {C as target} from './other.js'" : ''}`,
    })
    if (!direct) {
      const expected = await build(api, defaults())
      assert.equal(expected.entities.length, 1)
      assert.deepEqual(await build(api, delegated()), expected)
      continue
    }
    const classes = defaults().replace(k.DECLARATIONS, {
      name: 'team/classes',
      run(ctx) {
        ctx.analysis.exports = ctx.analysis.exports.filter(item => item.declaration && ts.isClassDeclaration(item.declaration))
        return declarations().run(ctx)
      },
    })
    assert.deepEqual((await build(api, classes)).entities, [])
    const stage = stripStage()
    assert.deepEqual(
      (await build(api, classes.replace(k.STRIP_INTERNAL, {name: 'team/wrap', run: ctx => stage.run(ctx)}))).entities.map(e => e.id),
      ['ts-api:fixture:.:target'],
    )
  }
})

test('an explicit wildcard draw replays on promotion', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const api = await replay(t, {
    'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': './src/index.ts', './*': './src/*.ts'}}),
    'src/index.ts': "/** @internal */\nexport {Sub} from './sub.js'",
    'src/sub.ts': 'export class Sub {x=1}',
  })
  const suppressed = defaults().replace(k.DECLARATIONS, {
    name: 'team/suppressed',
    run({analysis}) {
      const surfaces = new Map<string, string>()
      for (const item of analysis.exports) if (!item.reported) declare(analysis, {...item, reported: true}, surfaces)
    },
  })
  assert.deepEqual((await build(api, suppressed)).entities, [])
  const stage = stripStage()
  assert.deepEqual(
    (await build(api, suppressed.replace(k.STRIP_INTERNAL, {name: 'team/wrap', run: ctx => stage.run(ctx)}))).entities.map(e => e.id),
    subIds,
  )
})

test('early and delegated filters select the reporters visible at their stage', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  for (const internal of [true, false]) {
    const api = await replay(t, {
      'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': './src/index.ts', './*': './src/*.ts'}}),
      'src/index.ts': `${internal ? '/** @internal */\n' : ''}export {Sub} from './sub.js'`,
      'src/sub.ts': 'export class Sub {x=1}',
    })
    for (const early of [true, false]) {
      for (const reported of [true, false]) {
        let calls = 0
        const filter: ApiStage = {
          name: 'team/filter',
          run(ctx) {
            calls++
            ctx.analysis.exports = ctx.analysis.exports.filter(item => item.reported === reported && item.name === 'Sub')
            return early ? undefined : declarations().run(ctx)
          },
        }
        const pipe = early ? defaults().before(k.DECLARATIONS, filter) : defaults().replace(k.DECLARATIONS, filter)
        const expected = await build(api, pipe)
        assert.equal(expected.entities.length, internal && !reported ? 0 : 3)
        if (internal && reported) assert.ok(expected.entities.every(e => e.id.includes(':.%2Fsub:')))
        const stage = stripStage()
        const wrapped = pipe.replace(k.STRIP_INTERNAL, {name: 'team/wrap', run: ctx => stage.run(ctx)})
        if (internal) {
          assert.deepEqual(
            (await build(api, wrapped)).entities.map(e => e.id),
            reported ? [] : subIds,
          )
        } else {
          assert.deepEqual(await build(api, wrapped), expected)
        }
        assert.equal(calls, 2)
      }
    }
  }
})

test('a lowered typeof query must still resolve to the selected static side', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  for (const internal of [true, false]) {
    const api = await replay(t, {
      'src/impl.ts': 'export class C {static a=1}',
      'src/alt.ts': 'export class X {static b=2}',
      'src/mid.ts': `export * from './alt.js'\n${internal ? '/** @internal */\n' : ''}export {C as X} from './impl.js'`,
      'src/index.ts': "import * as ns from './mid.js'; export default ns.X",
    })
    for (const early of [true, false]) {
      const filter: ApiStage = {
        name: 'team/static',
        run(ctx) {
          ctx.analysis.exports = ctx.analysis.exports.filter(
            i => i.symbol && i.declaration && i.checker.getTypeOfSymbolAtLocation(i.symbol, i.declaration).getProperty('a'),
          )
          return early ? undefined : declarations().run(ctx)
        },
      }
      const pipe = early ? defaults().before(k.DECLARATIONS, filter) : defaults().replace(k.DECLARATIONS, filter)
      const expected = await build(api, pipe)
      assert.equal(expected.entities.length, internal ? 0 : 1)
      const stage = stripStage()
      const wrapped = pipe.replace(k.STRIP_INTERNAL, {name: 'team/wrap', run: ctx => stage.run(ctx)})
      if (internal) {
        assert.deepEqual(
          (await build(api, wrapped)).entities.map(e => e.id),
          ['ts-api:fixture:.:default'],
        )
      } else {
        assert.deepEqual(await build(api, wrapped), expected)
      }
    }
  }
})

test('a draw inserted before declarations adds to the subsequent built-in pass', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const api = await replay(t, {
    'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': './src/index.ts', './*': './src/*.ts'}}),
    'src/index.ts': "export {Sub} from './sub.js'",
    'src/sub.ts': 'export class Sub {x=1}',
  })
  const pipe = defaults()
    .after(k.EXPORTS, {
      name: 'team/drop',
      run({analysis}) {
        analysis.exports = analysis.exports.filter(item => item.entry.subpath !== '.')
      },
    })
    .before(k.DECLARATIONS, {
      name: 'team/index',
      run({analysis}) {
        const surfaces = new Map<string, string>()
        for (const item of analysis.exports) declare(analysis, {...item, reported: item.entry.subpath === './index'}, surfaces)
      },
    })
  const expected = await build(api, pipe.without(k.STRIP_INTERNAL))
  assert.equal(expected.entities.length, 6)
  for (const name of ['index', 'sub']) assert.ok(expected.entities.some(e => e.id === `ts-api:fixture:.%2F${name}:Sub`))
  const stage = stripStage()
  for (const selection of [pipe, pipe.replace(k.STRIP_INTERNAL, {name: 'team/wrap', run: ctx => stage.run(ctx)})]) {
    assert.deepEqual(
      (await build(api, selection)).entities.map(e => e.id),
      expected.entities.map(e => e.id),
    )
  }
})

test('a source decision by ID can hide a surviving format', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  for (const internal of [false, true]) {
    const api = await replay(t, {
      'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': {import: './src/esm.ts', require: './src/cjs.ts'}}}),
      'src/esm.ts': `${internal ? '/** @internal */\n' : ''}export const X=1`,
      'src/cjs.ts': 'export const X=1',
    })
    const pipe = defaults().before(k.DECLARATIONS, {
      name: 'team/first',
      run({analysis}) {
        const seen = new Set<string>()
        analysis.exports = analysis.exports.filter(item => {
          if (seen.has(item.id)) return false
          seen.add(item.id)
          return true
        })
      },
    })
    const expected = await build(api, pipe)
    assert.deepEqual(
      expected.entities.map(e => e.label),
      ['X'],
    )
    const stage = stripStage()
    const wrapped = pipe.replace(k.STRIP_INTERNAL, {name: 'team/wrap', run: ctx => stage.run(ctx)})
    if (internal) {
      assert.deepEqual(
        (await build(api, wrapped)).entities.map(e => e.id),
        [],
      )
    } else {
      assert.deepEqual(await build(api, wrapped), expected)
    }
  }
})

test('each filter sees current reporters even after an earlier draw or suppression', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  for (const suppress of [true, false]) {
    const api = await replay(t, {
      'package.json': JSON.stringify({
        name: 'fixture',
        type: 'module',
        exports: {'.': './src/index.ts', ...(suppress ? {'./a': './src/a.ts'} : {}), './*': './src/*.ts'},
      }),
      'src/index.ts': "export {Sub} from './sub.js'",
      ...(suppress ? {'src/a.ts': "/** @internal */\nexport {Sub} from './sub.js'"} : {}),
      'src/sub.ts': 'export class Sub {x=1}',
    })
    const pipe = defaults()
      .after(k.EXPORTS, {
        name: 'team/draw',
        run({analysis}) {
          const item = analysis.exports.find(i => i.entry.subpath === (suppress ? './sub' : '.'))
          assert.ok(item)
          declare(analysis, {...item, reported: !suppress}, new Map())
          analysis.exports = analysis.exports.filter(i => i.entry.subpath !== '.')
        },
      })
      .before(k.DECLARATIONS, {
        name: 'team/select',
        run({analysis}) {
          analysis.exports = analysis.exports.filter(i => i.reported)
        },
      })
    const expected = await build(api, pipe)
    assert.equal(expected.entities.length, suppress ? 3 : 6)
    const stage = stripStage()
    const wrapped = pipe.replace(k.STRIP_INTERNAL, {name: 'team/wrap', run: ctx => stage.run(ctx)})
    if (suppress) {
      assert.deepEqual(
        (await build(api, wrapped)).entities.map(e => e.id),
        [],
      )
    } else {
      assert.deepEqual(await build(api, wrapped), expected)
    }
  }
})

test('a wrapper with no declarations or members selects nothing even on promotion', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const api = await replay(t, {
    'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': './src/index.ts', './*': './src/*.ts'}}),
    'src/index.ts': "/** @internal */\nexport {Sub} from './sub.js'",
    'src/sub.ts': 'export class Sub {x=1}',
  })
  const stage = stripStage()
  const pipe = defaults().without(k.DECLARATIONS).without(k.MEMBERS)
  assert.deepEqual((await build(api, pipe)).entities, [])
  assert.deepEqual((await build(api, pipe.replace(k.STRIP_INTERNAL, {name: 'team/wrap', run: ctx => stage.run(ctx)}))).entities, [])
})

test('a namespace predicate can change after publication', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  for (const [form, expr] of Object.entries({
    variable: 'export const Y=ns.X',
    parenthesized: 'export default (ns.X)',
    reference: 'export default ns.x',
    chain: 'export default ns.X',
  })) {
    const reference = form === 'reference'
    const chain = form === 'chain'
    for (const internal of [false, true]) {
      if (chain && internal) continue
      const mid = chain
        ? "export {default as X} from './step.js'"
        : `export * from './alt.js'\n${internal ? '/** @internal */\n' : ''}export {${reference ? 'type T, x' : 'C as X'}} from './impl.js'`
      const api = await replay(t, {
        'src/impl.ts': reference ? 'export interface T {a:number}; export const x:T={a:1}' : 'export class C {static a=1}',
        'src/alt.ts': reference ? 'export interface T {b:number}; export const x:T={b:1}' : 'export class X {static b=2}',
        ...(chain ? {'src/step.ts': "import * as leaf from './impl.js';export default leaf.C"} : {}),
        'src/mid.ts': mid,
        'src/index.ts': `import * as ns from './mid.js';${expr}`,
      })
      const pipe = defaults().replace(k.DECLARATIONS, {
        name: 'team/pick',
        run(ctx) {
          ctx.analysis.exports = ctx.analysis.exports.filter(
            i => i.symbol && i.declaration && i.checker.getTypeOfSymbolAtLocation(i.symbol, i.declaration).getProperty('a'),
          )
          return declarations().run(ctx)
        },
      })
      const expected = await build(api, pipe)
      assert.equal(expected.entities.length, internal ? 0 : 1, form)
      const stage = stripStage()
      const wrapped = pipe.replace(k.STRIP_INTERNAL, {name: 'team/wrap', run: ctx => stage.run(ctx)})
      if (internal) {
        assert.deepEqual(
          (await build(api, wrapped)).entities.map(e => e.id),
          [form === 'variable' ? 'ts-api:fixture:.:Y' : 'ts-api:fixture:.:default'],
        )
      } else {
        assert.deepEqual(await build(api, wrapped), expected)
      }
    }
  }
})

test('manual wildcard draws survive removal of the first format condition', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const shared = "export {Sub} from './shared.js'"
  for (const internal of [true, false]) {
    const api = await replay(t, {
      'package.json': JSON.stringify({
        name: 'fixture',
        type: 'module',
        exports: {'.': './src/index.ts', './*': {import: './src/*.ts', require: './src/*.cts'}},
      }),
      'src/shared.ts': 'export class Sub {x=1}',
      'src/index.ts': shared,
      'src/sub.ts': (internal ? '/** @internal */\n' : '') + shared,
      'src/sub.cts': shared,
    })
    const manual = defaults().replace(k.DECLARATIONS, {
      name: 'team/manual',
      run({analysis}) {
        const surfaces = new Map<string, string>()
        for (const item of analysis.exports) declare(analysis, {...item, reported: true}, surfaces)
      },
    })
    const expected = await build(api, manual)
    assert.equal(expected.entities.length, 12)
    assert.ok(expected.entities.some(entity => entity.id === 'ts-api:fixture:.%2Fsub:Sub'))
    const stage = stripStage()
    assert.deepEqual(await build(api, manual.replace(k.STRIP_INTERNAL, {name: 'team/wrap', run: ctx => stage.run(ctx)})), expected)
    const unique = defaults().replace(k.DECLARATIONS, {
      name: 'team/unique',
      run({analysis}) {
        const surfaces = new Map<string, string>()
        for (const item of analysis.exports) declare(analysis, {...item, reported: !analysis.has(item.id)}, surfaces)
      },
    })
    assert.deepEqual(await build(api, unique), expected)
    const wrapped = unique.replace(k.STRIP_INTERNAL, {name: 'team/wrap', run: ctx => stage.run(ctx)})
    if (internal) {
      assert.deepEqual(
        (await build(api, wrapped)).entities.map(e => e.id),
        expected.entities.map(e => e.id).filter(id => !id.includes(':.%2Fsub:')),
      )
    } else {
      assert.deepEqual(await build(api, wrapped), expected)
    }
  }
})

test('delegated declaration draws publish the surviving overload', async t => {
  for (const internal of [false, true]) {
    const marker = internal ? '/** @internal */\n' : ''
    const api = await replay(t, {
      'src/index.ts': `export namespace ns {
${marker}export function X(a:1):1; export function X(a:2):2; export function X(a:1|2){return a}
export namespace X {export const k=1}
}
export default ns.X`,
    })
    const expected = await build(api, defaults())
    assert.deepEqual(await build(api, delegated()), expected)
  }
})

test('delegated selection follows a default property access back to the resolved member', async t => {
  for (const text of ['namespace ns { export const x = 1 }; export default ns.x', 'enum E { A = 1 }; export default E.A']) {
    const api = await replay(t, {'src/index.ts': text})
    const expected = await build(api, defaults())
    assert.deepEqual(
      expected.entities.map(e => e.label),
      ['default'],
    )
    assert.deepEqual(await build(api, delegated()), expected)
  }
})

test('delegated selection follows re-exported CommonJS expressions and identifiers', async t => {
  for (const text of ['export = 1+1', 'const v = 1; export = v']) {
    const api = await replay(t, {'src/sub.cts': text, 'src/index.ts': "import sub from './sub.cjs'; export {sub}"})
    const expected = await build(api, defaults())
    assert.deepEqual(
      expected.entities.map(e => e.label),
      ['sub'],
    )
    assert.deepEqual(await build(api, delegated()), expected)
  }
})

test('delegated selection follows lowered default expressions to their mapped export', async t => {
  for (const text of ['export default 1+1', 'export default {a:1}', 'const x=2; export default x']) {
    const api = await replay(t, {'src/index.ts': text})
    const expected = await build(api, defaults())
    assert.deepEqual(
      expected.entities.map(e => e.label),
      ['default'],
    )
    assert.deepEqual(await build(api, delegated()), expected)
  }
})

test('delegated selection follows each lowered binding, including renamed elements', async t => {
  for (const text of ['export const {x}={x:1}', 'export const {a:x,y}={a:1,y:2}', 'export const x=1']) {
    const api = await replay(t, {'src/index.ts': text})
    const expected = await build(api, defaults())
    assert.deepEqual(
      expected.entities.map(e => e.label),
      text.includes('y') ? ['x', 'y'] : ['x'],
    )
    assert.deepEqual(await build(api, delegated()), expected)
  }
})

test('a declaration-aware exports stage sees the published binding on its first and only call', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const api = await replay(t, {
    'src/index.ts': "/** @internal */\nexport const Bar=1;export * from './real.js'",
    'src/real.ts': 'export class Bar {prop=1}',
  })
  let calls = 0
  const pipe = defaults().replace(k.EXPORTS, {
    name: 'team/classes',
    run({analysis}) {
      calls++
      analysis.exports = exportsOf(analysis).filter(i => i.declaration && ts.isClassDeclaration(i.declaration))
    },
  })
  const expected = await build(api, defaults())
  assert.equal(expected.entities.length, 3)
  assert.deepEqual(await build(api, pipe.replace(k.STRIP_INTERNAL, {name: 'team/publish', run: stripStage().run})), expected)
  assert.equal(calls, 1)
  assert.deepEqual((await build(api, pipe.without(k.STRIP_INTERNAL))).entities, [])
  const strip = stripStage()
  assert.deepEqual(
    (await build(api, pipe.replace(k.STRIP_INTERNAL, {name: 'team/opaque', run: ctx => strip.run(ctx)}))).entities.map(e => e.id),
    [],
  )
  assert.equal(calls, 3)
})

test('annotated variables retain their declared type regardless of initializer syntax', async t => {
  for (const expression of ['o.v', 'v']) {
    const api = await replay(t, {
      'src/index.ts': `export interface Base {a:number}; export type Id=string;
      const o={v:{a:1},id:'x'}; const v=o.v; const id=o.id;
      export const Y:Base=${expression};export const key:Id=${expression === 'v' ? 'id' : 'o.id'}`,
    })
    const expected = await build(api, defaults())
    assert.ok(expected.entities.some(e => e.data?.signature === 'Y: Base'))
    assert.ok(expected.entities.some(e => e.data?.signature === 'key: string'))
    assert.deepEqual(await build(api, delegated()), expected)
  }
})

test('a delegated declarations pass draws published nested type bindings', async t => {
  for (const type of [
    'T[]',
    'Promise<T>',
    'T | null',
    'Readonly<T>',
    'T & {c:number}',
    'T',
    '()=>T',
    '{v:T}',
    '(a:T)=>void',
    '{[k:string]:T}',
    'new()=>T',
  ]) {
    for (const internal of [true, false]) {
      const api = await replay(t, {
        'tsconfig.json': config(true, true),
        'src/impl.ts': `export interface T {a:number}; export declare const x:${type}`,
        'src/alt.ts': `export interface T {b:number}; export declare const x:${type}`,
        'src/mid.ts': `export * from './alt.js'\n${internal ? '/** @internal */\n' : ''}export {type T,x} from './impl.js'`,
        'src/index.ts': `import * as ns from './mid.js';export default ${type === 'T' ? "ns['x']" : 'ns.x'}`,
      })
      const expected = await build(api, defaults())
      assert.equal(expected.entities.length, 1)
      const signature = expected.entities[0]?.data?.signature
      assert.ok(typeof signature === 'string')
      assert.match(signature, internal ? /b: number/u : /a: number/u)
      assert.deepEqual(await build(api, delegated()), expected)
    }
  }
})

test('a completed draw belongs to each requested format, not the first ID or final queue', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  for (const internal of [true, false]) {
    const api = await replay(t, {
      'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': {import: './src/esm.ts', require: './src/cjs.ts'}}}),
      'src/esm.ts': `${internal ? '/** @internal */\n' : ''}export const X=1`,
      'src/cjs.ts': 'export const X=1',
    })
    const expected = await build(api, defaults())
    assert.deepEqual(
      expected.entities.map(e => e.label),
      ['X'],
    )
    const clear: ApiStage = {
      name: 'team/clear',
      run({analysis}) {
        analysis.exports = []
      },
    }
    const manual: ApiStage = {
      name: 'team/all',
      run({analysis}) {
        const surfaces = new Map<string, string>()
        for (const i of analysis.exports) declare(analysis, i, surfaces)
        analysis.exports = []
      },
    }
    const strip = stripStage()
    for (const pipe of [defaults().after(k.DECLARATIONS, clear), defaults().before(k.DECLARATIONS, manual)]) {
      assert.deepEqual(await build(api, pipe), expected)
      assert.deepEqual(await build(api, pipe.replace(k.STRIP_INTERNAL, {name: 'team/wrap', run: ctx => strip.run(ctx)})), expected)
    }
  }
})

test('a later manual pass draws the current reporter, while a slotless forward alone draws nothing', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const strip = stripStage()
  const forward: ApiStage = {name: 'team/forward', run: ctx => strip.run(ctx)}
  const pkg = JSON.stringify({name: 'fixture', type: 'module', exports: {'.': './src/index.ts', './*': './src/*.ts'}})
  const files = {'package.json': pkg, 'src/index.ts': "export {Sub} from './sub.js'", 'src/sub.ts': 'export class Sub {x=1}'}
  const api = await replay(t, files)
  const source = defaults().without(k.DECLARATIONS).without(k.STRIP_INTERNAL)
  const promoted = await replay(t, {...files, 'src/index.ts': `/** @internal */\n${files['src/index.ts']}`})
  for (const pipe of [source.after(k.MEMBERS, forward), source.without(k.MEMBERS).after(k.EXPORTS, forward)]) {
    assert.deepEqual((await build(promoted, pipe)).entities, [])
  }
  const staged = source.after(
    k.EXPORTS,
    {
      name: 'team/root',
      run({analysis}) {
        const root = analysis.exports.find(i => i.entry.subpath === '.')
        assert.ok(root)
        declare(analysis, root, new Map())
        analysis.exports = analysis.exports.filter(i => i !== root)
      },
    },
    {
      name: 'team/rest',
      run({analysis}) {
        const surfaces = new Map<string, string>()
        for (const i of analysis.exports) if (i.reported) declare(analysis, i, surfaces)
      },
    },
  )
  const expected = await build(api, staged.after(k.MEMBERS, strip))
  assert.equal(expected.entities.length, 6)
  assert.deepEqual(await build(api, staged.after(k.MEMBERS, forward)), expected)
})

test('deduplication before a source predicate can miss a surviving format', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const api = await replay(t, {
    'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': {import: './src/esm.ts', require: './src/cjs.ts'}}}),
    'src/esm.ts': '/** @internal */\nexport const X={b:2}',
    'src/cjs.ts': 'export const X={a:1}',
  })
  const pipe = defaults().before(k.DECLARATIONS, {
    name: 'team/first',
    run({analysis}) {
      analysis.exports = analysis.exports
        .filter((item, index, all) => all.findIndex(i => i.id === item.id) === index)
        .filter(i => i.symbol && i.declaration && i.checker.getTypeOfSymbolAtLocation(i.symbol, i.declaration).getProperty('a'))
    },
  })
  const expected = await build(api, pipe)
  assert.deepEqual(
    expected.entities.map(e => e.label),
    ['X'],
  )
  const strip = stripStage()
  assert.deepEqual(
    (await build(api, pipe.replace(k.STRIP_INTERNAL, {name: 'team/wrap', run: ctx => strip.run(ctx)}))).entities.map(e => e.id),
    [],
  )
})

test('withdrawing an entire entry drops its diagnostics but never conceals a format conflict', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const withdraw: ApiStage = {
    name: 'team/remove',
    run({analysis}) {
      for (const item of analysis.exports) if (item.name === 'bad') analysis.remove(item.id)
      analysis.exports = analysis.exports.filter(i => i.name !== 'bad')
    },
  }
  for (const ext of ['ts', 'd.ts']) {
    const api = await replay(t, {
      'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': './src/index.ts', './bad': `./src/bad.${ext}`}}),
      'src/index.ts': 'export const ok=1',
      [`src/bad.${ext}`]: 'export declare function bad(): Missing',
    })
    await assert.rejects(build(api, defaults()), /Missing/u)
    const early = await build(api, defaults().before(k.DECLARATIONS, withdraw))
    assert.deepEqual(
      early.entities.map(e => e.label),
      ['ok'],
    )
    const late = defaults().after(k.DECLARATIONS, withdraw)
    assert.deepEqual((await build(api, late)).entities, early.entities)
    const strip = stripStage()
    assert.deepEqual(
      (await build(api, late.replace(k.STRIP_INTERNAL, {name: 'team/wrap', run: ctx => strip.run(ctx)}))).entities,
      early.entities,
    )
  }
  const conflict = await replay(t, {
    'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': {import: './src/a.ts', require: './src/b.ts'}}}),
    'src/a.ts': 'export const bad=1',
    'src/b.ts': 'export const bad=2',
  })
  await assert.rejects(build(conflict, defaults().after(k.DECLARATIONS, withdraw)), /Conflicting public exports/u)
})

test('a full replay draws value queries and type aliases even when the value itself has a stable declaration', async t => {
  for (const hidden of [false, true]) {
    for (const [impl, alt, selection] of [
      ['export const x=1', "export const x='s'", 'export const y:typeof ns.x=ns.x'],
      ['export const x=Symbol()', 'export const x=Symbol()', 'export default ns.x'],
      [
        'export interface T{a:number};export const T=1;export declare const x:T',
        'export interface T{b:number};export const T=1;export declare const x:T',
        'export const {x}=ns',
      ],
      [
        'export interface T{a:number};export declare const x:T',
        'export interface T{b:number};export declare const x:T',
        'export type Cur=ns.T|null;export const y:Cur=ns.x',
      ],
    ] as const) {
      const api = await replay(t, {
        'src/impl.ts': impl,
        'src/alt.ts': alt,
        'src/mid.ts': `export * from './alt.js'\n${hidden ? '/** @internal */\n' : ''}export {${impl.includes('interface') ? 'T,' : ''}x} from './impl.js'`,
        'src/index.ts': `import * as ns from './mid.js';${selection}`,
      })
      const expected = await build(api, defaults())
      assert.ok(expected.entities.length)
      assert.deepEqual(await build(api, delegated()), expected)
    }
  }
})

test('replay compares emitted names, not checker union order, widening or private alias expansion', async t => {
  const api = await replay(t, {
    'src/types.ts': 'export interface A{a:number};export interface B{b:number};type Pair=A|B;export declare function make():Pair',
    'src/index.ts': `import {A,B,make} from './types.js'
/** @internal */
export const first:B={b:1}
export const x:A|B={a:1}
export const y=make()
export enum E {A,B,C}
declare const cond:boolean
export const z=cond?E.A:E.B`,
  })
  const expected = await build(api, defaults())
  assert.deepEqual(
    expected.entities.map(e => e.label),
    ['E', 'x', 'y', 'z'],
  )
  assert.deepEqual(await build(api, delegated()), expected)
})

test('a wrapped pass respects reordered wildcard exports and checks reporters unmasked by a filter', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const wrap: ApiStage = {name: 'team/wrap', run: c => stripStage().run(c)}
  const reordered = await replay(t, {
    'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'./*': './src/*.ts'}}),
    'src/a.ts': "export {Foo} from '../shared/impl.js'",
    'src/b.ts': "export {Foo} from '../shared/impl.js'",
    'shared/impl.ts': 'export class Foo {}',
  })
  const reverse = defaults().before(k.DECLARATIONS, {
    name: 'team/order',
    run({analysis}) {
      analysis.exports.reverse()
    },
  })
  const expected = await build(reordered, reverse)
  assert.ok(expected.entities[0]?.id.includes(':.%2Fb:Foo'))
  assert.deepEqual(await build(reordered, reverse.replace(k.STRIP_INTERNAL, wrap)), expected)

  const masked = await replay(t, {
    'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': './src/index.ts', './*': './src/*.ts'}}),
    'src/index.ts': "export {Sub} from './real.js'",
    'src/real.ts': 'export class Sub {pub=1}',
    'src/sub.ts': "/** @internal */\nexport const Sub=1;export * from './real.js'",
  })
  const filter = defaults().before(k.DECLARATIONS, {
    name: 'team/variables',
    run({analysis}) {
      analysis.exports = analysis.exports.filter(i => i.declaration && ts.isVariableDeclaration(i.declaration))
    },
  })
  assert.deepEqual((await build(masked, filter)).entities, [])
  assert.deepEqual(
    (await build(masked, filter.replace(k.STRIP_INTERNAL, wrap))).entities.map(e => e.id),
    ['ts-api:fixture:.%2Fsub:Sub', 'ts-api:fixture:.%2Fsub:Sub:constructor', 'ts-api:fixture:.%2Fsub:Sub:instance:pub'],
  )
})

test('a replacement and its follow-up selector use the same reporters as two inserted stages', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const api = await replay(t, {
    'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': './src/index.ts', './*': './src/*.ts'}}),
    'src/index.ts': "export {Sub} from './sub.js'",
    'src/sub.ts': 'export class Sub {pub=1}',
  })
  const first: ApiStage = {
    name: 'team/drop',
    run({analysis}) {
      analysis.exports = analysis.exports.filter(i => i.entry.subpath !== '.')
    },
  }
  const next: ApiStage = {
    name: 'team/draw',
    run(c) {
      c.analysis.exports = c.analysis.exports.filter(i => i.reported)
      return declarations().run(c)
    },
  }
  const expected = await build(api, defaults().without(k.DECLARATIONS).after(k.EXPORTS, first, next))
  assert.equal(expected.entities.length, 3)
  const pipe = defaults().replace(k.DECLARATIONS, first).after(first.name, next)
  assert.deepEqual(await build(api, pipe), expected)
  assert.deepEqual(await build(api, pipe.replace(k.STRIP_INTERNAL, {name: 'team/wrap', run: c => stripStage().run(c)})), expected)
})

test('replay checks conflicts only within the surfaces map supplied to declare', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const api = await replay(t, {
    'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': {import: './src/a.ts', require: './src/b.ts'}}}),
    'src/a.ts': 'export const X=1',
    'src/b.ts': 'export const X=2',
  })
  for (const shared of [true, false]) {
    const pipe = defaults().replace(k.DECLARATIONS, {
      name: 'team/draw',
      run({analysis}) {
        const group = new Map<string, string>()
        for (const item of analysis.exports) declare(analysis, item, shared ? group : new Map<string, string>())
      },
    })
    const wrapped = pipe.replace(k.STRIP_INTERNAL, {name: 'team/wrap', run: c => stripStage().run(c)})
    if (shared) await assert.rejects(build(api, wrapped), /Conflicting public exports/u)
    else assert.deepEqual(await build(api, wrapped), await build(api, pipe))
  }
})

test('an entry hook does not change the source view of a post-draw hook', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const api = await replay(t, {'src/index.ts': '/** @internal */\nexport const hidden=1;export const x=1'})
  const pipe = defaults().after(k.DECLARATIONS, {
    name: 'team/check',
    run({analysis}) {
      assert.ok(analysis.exports.some(i => i.name === 'hidden'))
    },
  })
  assert.deepEqual(await build(api, pipe.after(k.ENTRIES, {name: 'team/noop', run: () => undefined})), await build(api, pipe))
})

test('a signature query resolves its own parameter before a same-named outer value', async t => {
  const api = await replay(t, {
    'src/index.ts': `const x = 1
export declare const f:(x:string)=>typeof x
export type F=(x:{a:string})=>typeof x.a
export declare const g:<T>(x:T)=>typeof x
export type Outer=typeof x`,
  })
  const expected = await build(api, defaults())
  assert.equal(expected.entities.find(e => e.label === 'f')?.data?.signature, 'f(x: string): string')
  assert.equal(expected.entities.find(e => e.label === 'Outer')?.data?.signature, 'type Outer = 1')
  assert.deepEqual(await build(api, delegated()), expected)
})

test('a wrapped selection follows generic defaults, queried values and both sides of a merged alias', async t => {
  for (const marker of ['', '/** @internal */\n']) {
    const base = {
      'src/impl.ts': 'export interface T{a:number}',
      'src/alt.ts': 'export interface T{b:number}',
      'src/mid.ts': `export * from './alt.js'\n${marker}export {T} from './impl.js'`,
    }
    const ns = "import * as ns from './mid.js';"
    for (const fixture of [
      {'src/index.ts': `${ns}export type A<U=ns.T>=U;export declare const y:A`},
      {'src/index.ts': `${ns}declare const b:ns.T;export declare const y:typeof b`},
      {'src/index.ts': `${ns}export type X=ns.T;export const X=1`},
      {
        'src/types.d.ts': `${ns}export type Cur=ns.T|null`,
        'src/index.ts': "import type {Cur} from './types.js';export declare const y:Cur",
      },
    ]) {
      const api = await replay(t, {...base, ...fixture})
      const expected = await build(api, defaults())
      assert.ok(expected.entities.length)
      assert.deepEqual(await build(api, delegated()), expected)
    }
  }
})

test('qualified type names ignore value shadows and a default query can follow a lowered object', async t => {
  for (const text of ['export default {a:1}', 'const d={a:1};export default d']) {
    const api = await replay(t, {
      'src/b.ts': text,
      'src/index.ts': `import d from './b.js'
export const Intl={x:1}
export const a:Intl.NumberFormatOptions={}
export const y:typeof d=d`,
    })
    const expected = await build(api, defaults())
    assert.equal(expected.entities.length, 3)
    assert.deepEqual(await build(api, delegated()), expected)
  }
})

test('a queried member can be lowered by object inference or a parameter property', async t => {
  for (const code of [
    'export const c={p:1}',
    'export declare const c:{p:number}',
    'export class C{constructor(public p:number){}};export const c=new C(1)',
    'export class C{p=1};export const c=new C()',
  ]) {
    const api = await replay(t, {'src/index.ts': `${code};export const y:typeof c.p=c.p`})
    const expected = await build(api, defaults())
    assert.equal(expected.entities.find(e => e.label === 'y')?.data?.signature, 'y: number')
    assert.deepEqual(await build(api, delegated()), expected)
  }
})

for (const [shape, source] of [
  ['inferred object', 'declare const value:ns.T;const c={p:value}'],
  ['parameter property', 'class C{constructor(public p:ns.T){}};declare const c:C'],
  ['getter', 'class C{get p():ns.T{throw 0}};declare const c:C'],
  ['inferred getter', 'declare const v:ns.T;class C{get p(){return v}};declare const c:C'],
  ['setter first', 'class C{set p(v:ns.T){} get p():ns.T{throw 0}};declare const c:C'],
  ['generic class', 'class Box<U>{constructor(public p:U){}};declare const c:Box<ns.T>'],
  ['generic interface', 'interface Box<U>{p:U};declare const c:Box<ns.T>'],
  ['mapped receiver', "declare const c:Record<'p',ns.T>"],
] as const) {
  test(`a queried ${shape} member keeps its named type binding through emit`, async t => {
    const k = TYPESCRIPT_PUBLIC_API
    for (const marker of ['', '/** @internal */\n']) {
      const api = await replay(t, {
        'src/impl.ts': 'export interface T{a:number}',
        'src/alt.ts': 'export interface T{b:number}',
        'src/mid.ts': `export * from './alt.js'\n${marker}export {T} from './impl.js'`,
        'src/index.ts': `import * as ns from './mid.js';${source};export const y:typeof c.p=c.p`,
      })
      for (const field of ['a', 'b']) {
        const select: ApiStage = {
          name: 'team/field',
          run({analysis}) {
            analysis.exports = analysis.exports.filter(({symbol, declaration, checker}) =>
              Boolean(symbol && declaration && checker.getTypeOfSymbolAtLocation(symbol, declaration).getProperty(field)),
            )
          },
        }
        const direct = defaults().before(k.DECLARATIONS, select)
        const wrapped = direct.replace(k.STRIP_INTERNAL, {name: 'team/wrap', run: ctx => stripStage().run(ctx)})
        const expected = await build(api, direct)
        const published = marker ? 'b' : 'a'
        assert.deepEqual(
          expected.entities.map(e => e.data?.signature),
          field === published ? [`y: { ${published}: number }`] : [],
        )
        if (marker) {
          assert.deepEqual(
            (await build(api, wrapped)).entities.map(e => e.id),
            field === 'a' ? ['ts-api:fixture:.:y'] : [],
          )
        } else {
          assert.deepEqual(await build(api, wrapped), expected)
        }
      }
    }
  })
}

test('a queried property does not depend on a sibling in an emitted object literal', async t => {
  for (const source of ['declare const c:{p:{a:number},q:ns.T}', 'declare const v:ns.T;const c={p:{a:1},q:v}']) {
    const api = await replay(t, {
      'src/impl.ts': 'export interface T{a:number}',
      'src/alt.ts': 'export interface T{b:number}',
      'src/mid.ts': "export * from './alt.js'\n/** @internal */\nexport {T} from './impl.js'",
      'src/index.ts': `import * as ns from './mid.js';${source};export const y:typeof c.p=c.p`,
    })
    const expected = await build(api, defaults())
    assert.deepEqual(
      expected.entities.map(e => e.data?.signature),
      ['y: { a: number }'],
    )
    assert.deepEqual(await build(api, delegated()), expected)
  }
})

test('a suppressed wildcard does not retain diagnostics of a withdrawn fixed reporter', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const api = await replay(t, {
    'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': './src/index.ts', './*': './src/*.d.ts'}}),
    'src/index.ts': "export {bad} from './bad.js';export const ok=1",
    'src/bad.d.ts': 'export declare function bad():Missing',
  })
  const drop: ApiStage = {
    name: 'team/drop',
    run({analysis}) {
      for (const item of analysis.exports) if (item.name === 'bad') analysis.remove(item.id)
      analysis.exports = analysis.exports.filter(i => i.name !== 'bad')
    },
  }
  const expected = await build(api, defaults().before(k.DECLARATIONS, drop))
  assert.deepEqual(
    expected.entities.map(e => e.label),
    ['ok'],
  )
  assert.deepEqual(await build(api, defaults().after(k.DECLARATIONS, drop)), expected)
  await assert.rejects(build(api, defaults()), /Missing/u)
})

async function withdrawnWildcard(t: TestContext, marker: string, extra: Record<string, string> = {}) {
  const api = await replay(t, {
    ...extra,
    'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': './src/index.ts', './*': './src/*.ts'}}),
    'src/index.ts': "export {Sub} from '../shared/impl.js'",
    'src/a.ts': `${marker}export {Sub} from '../shared/impl.js'`,
    'src/b.ts': "export {Sub} from '../shared/impl.js'",
    'shared/impl.ts': 'export class Sub {pub=1}',
  })
  const withdraw: ApiStage = {
    name: 'team/withdraw',
    run({analysis}) {
      for (const item of analysis.exports) if (item.entry.subpath === '.') analysis.remove(item.id)
      analysis.exports = analysis.exports.filter(item => item.entry.subpath !== '.')
    },
  }
  return {api, withdraw, pipe: delegated().after('team/all', withdraw)}
}

test('a post-draw observer cannot turn a withdrawal into a wildcard selector', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const {api, withdraw, pipe} = await withdrawnWildcard(t, '/** @internal */\n')
  const expected = await build(api, defaults().after(k.DECLARATIONS, withdraw))
  assert.deepEqual(expected.entities, [])
  assert.deepEqual(await build(api, pipe), expected)
  const observed = pipe.before(k.MEMBERS, {name: 'team/observe', run: () => undefined})
  assert.deepEqual(await build(api, observed), expected)
  // Looking at the completed draw or the remaining subpaths does not select a reporter.
  const inspect = pipe.before(k.MEMBERS, {
    name: 'team/inspect',
    run({analysis}) {
      assert.deepEqual(analysis.entities(), [])
      assert.deepEqual(
        analysis.exports.map(item => item.entry.subpath),
        ['./a', './b', './index'],
      )
    },
  })
  assert.deepEqual(await build(api, inspect), expected)
  assert.deepEqual(
    (await build(api, observed.before(k.MEMBERS, {name: 'team/redraw', run: c => declarations().run(c)}))).entities.map(e => e.id),
    ['ts-api:fixture:.%2Fb:Sub', 'ts-api:fixture:.%2Fb:Sub:constructor', 'ts-api:fixture:.%2Fb:Sub:instance:pub'],
  )
})

test('post-draw source selection can miss a promoted reporter', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  for (const marker of ['', '/** @internal */\n']) {
    const {api, pipe} = await withdrawnWildcard(t, marker)
    let calls = 0
    const select = pipe.before(k.MEMBERS, {
      name: 'team/pick-b',
      run({analysis}) {
        calls++
        const surfaces = new Map<string, string>()
        for (const item of analysis.exports) {
          if (item.reported && item.entry.subpath === './b') declare(analysis, item, surfaces)
        }
      },
    })
    const direct = select.replace('team/wrap', {name: 'team/publish', run: stripStage().run})
    const expected = await build(api, direct)
    const id = 'ts-api:fixture:.%2Fb:Sub'
    assert.deepEqual(
      expected.entities.map(e => e.id),
      marker ? [id, `${id}:constructor`, `${id}:instance:pub`] : [],
    )
    assert.equal(calls, 1)
    if (marker) {
      assert.deepEqual(
        (await build(api, select)).entities.map(e => e.id),
        [],
      )
    } else {
      assert.deepEqual(await build(api, select), expected)
    }
    assert.equal(calls, 2)
    // Even a read for logging is indistinguishable from a predicate that selected nothing.
    const reports: string[] = []
    const log = pipe.before(k.MEMBERS, {
      name: 'team/log',
      run({analysis}) {
        for (const item of analysis.exports) if (item.reported) reports.push(item.entry.subpath)
      },
    })
    assert.deepEqual((await build(api, log)).entities, [])
    assert.deepEqual(reports, ['./a'])
  }
})

for (const timing of ['saved', 'after members'] as const) {
  test(`a reporter read ${timing} still checks the queue that supplied it`, async t => {
    const k = TYPESCRIPT_PUBLIC_API
    for (const marker of ['', '/** @internal */\n']) {
      const {api, pipe} = await withdrawnWildcard(t, marker)
      let saved: Api['exports'] = []
      let calls = 0
      const collect = pipe.before(k.MEMBERS, {
        name: 'team/save',
        run({analysis}) {
          saved = analysis.exports.filter(item => item.entry.subpath === './b')
        },
      })
      const select: ApiStage = {
        name: 'team/select',
        run({analysis}) {
          calls++
          const items = timing === 'saved' ? saved : analysis.exports.filter(item => item.entry.subpath === './b')
          const surfaces = new Map<string, string>()
          for (const item of items) if (item.reported) declare(analysis, item, surfaces)
        },
      }
      const wrapped = timing === 'saved' ? collect.before(k.MEMBERS, select) : collect.after(k.MEMBERS, select)
      const expected = await build(api, wrapped.replace('team/wrap', {name: 'team/publish', run: stripStage().run}))
      const id = 'ts-api:fixture:.%2Fb:Sub'
      const ids = timing === 'saved' ? [id, `${id}:constructor`, `${id}:instance:pub`] : [id]
      assert.deepEqual(
        expected.entities.map(e => e.id),
        marker ? ids : [],
      )
      if (marker) {
        assert.deepEqual(
          (await build(api, wrapped)).entities.map(e => e.id),
          [],
        )
      } else {
        assert.deepEqual(await build(api, wrapped), expected)
      }
      assert.equal(calls, 2)
    }
  })
}

test('reading an unrelated reporter does not select a promoted wildcard', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  for (const marker of ['', '/** @internal */\n']) {
    const {api, pipe} = await withdrawnWildcard(t, marker, {'src/keep.ts': 'export const Keep=1'})
    const observe = pipe
      .before(k.MEMBERS, {
        name: 'team/keep',
        run({analysis}) {
          assert.equal(analysis.exports.find(item => item.name === 'Keep')?.reported, true)
        },
      })
      .before(k.MEMBERS, {name: 'team/next', run: () => undefined})
    const expected = await build(api, observe.replace('team/wrap', {name: 'team/publish', run: stripStage().run}))
    assert.deepEqual(
      expected.entities.map(e => e.id),
      ['ts-api:fixture:.%2Fkeep:Keep'],
    )
    assert.deepEqual(await build(api, observe), expected)
  }
})

test('a wrapper replays explicit draws but cannot infer a different first reporter', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  for (const marker of ['', '/** @internal */\n']) {
    const api = await replay(t, {
      'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': './src/index.ts', './*': './src/*.ts'}}),
      'src/index.ts': "export {Sub} from '../shared/impl.js'",
      'src/a.ts': `${marker}export class Alpha {one=1}`,
      'src/b.ts': "export {Sub} from '../shared/impl.js'",
      'shared/impl.ts': 'export class Sub {two=2}',
    })
    const pipe = delegated().after('team/all', {
      name: 'team/withdraw',
      run({analysis}) {
        for (const item of analysis.exports) if (item.entry.subpath === '.') analysis.remove(item.id)
        analysis.exports = analysis.exports.filter(item => item.entry.subpath !== '.')
      },
    })
    for (const select of ['first', './a', './b']) {
      const picks: (string | undefined)[] = []
      const wrapped = pipe.before(k.MEMBERS, {
        name: 'team/choose',
        run({analysis}) {
          const hit = analysis.exports.find(item => (select === 'first' || item.entry.subpath === select) && item.reported)
          picks.push(hit?.entry.subpath)
          if (hit?.entry.subpath === './b') declare(analysis, hit, new Map())
        },
      })
      const direct = wrapped.replace('team/wrap', {name: 'team/publish', run: stripStage().run})
      const a = 'ts-api:fixture:.%2Fa:Alpha'
      const b = 'ts-api:fixture:.%2Fb:Sub'
      const kept = marker ? [] : [a, `${a}:constructor`, `${a}:instance:one`]
      const withB = [...kept, b, `${b}:constructor`, `${b}:instance:two`]
      const first = marker ? './b' : './a'
      const explicit = marker && select === './a' ? undefined : select
      const publishedPick = select === 'first' ? first : explicit
      assert.deepEqual(
        (await build(api, direct)).entities.map(e => e.id),
        publishedPick === './b' ? withB : kept,
      )
      // The two source callbacks both see Alpha and issue no draw. Never retry either callback.
      assert.deepEqual(
        (await build(api, wrapped)).entities.map(e => e.id),
        select === './b' ? withB : kept,
      )
      assert.deepEqual(picks, [publishedPick, select === 'first' ? './a' : select])
    }
  }
})

test('logging a stripped reporter does not reject an unrelated namesake', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  for (const name of ['Sub', 'Other']) {
    const api = await replay(t, {
      'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': './src/index.ts', './*': './src/*.ts'}}),
      'src/index.ts': 'export const Stable=1',
      'src/a.ts': '/** @internal */\nexport class Sub {one=1}',
      'src/b.ts': `export class ${name} {two=2}`,
    })
    const seen: (boolean | undefined)[] = []
    const wrapped = delegated().before(k.MEMBERS, {
      name: 'team/log',
      run({analysis}) {
        seen.push(analysis.exports.find(item => item.entry.subpath === './a')?.reported)
      },
    })
    const expected = await build(api, defaults())
    const id = `ts-api:fixture:.%2Fb:${name}`
    assert.deepEqual(
      expected.entities.map(e => e.id),
      [id, `${id}:constructor`, `${id}:instance:two`, 'ts-api:fixture:.:Stable'],
    )
    assert.deepEqual(await build(api, wrapped), expected)
    assert.deepEqual(seen, [true])
  }
})

function delegated() {
  const k = TYPESCRIPT_PUBLIC_API
  const original = declarations()
  const strip = stripStage()
  return defaults()
    .replace(k.DECLARATIONS, {name: 'team/all', run: ctx => original.run(ctx)})
    .replace(k.STRIP_INTERNAL, {name: 'team/wrap', run: ctx => strip.run(ctx)})
}

test('short-circuit source reads can miss a promoted wildcard while unrelated draws stay independent', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  for (const marker of ['', '/** @internal */\n']) {
    const {api, pipe} = await withdrawnWildcard(t, marker)
    const select = pipe.before(k.MEMBERS, {
      name: 'team/find',
      run({analysis}) {
        const hit = analysis.exports.find(item => item.name === 'Sub' && item.reported)
        if (hit?.entry.subpath === './b') declare(analysis, hit, new Map())
      },
    })
    const expected = await build(api, select.replace('team/wrap', {name: 'team/publish', run: stripStage().run}))
    const id = 'ts-api:fixture:.%2Fb:Sub'
    assert.deepEqual(
      expected.entities.map(e => e.id),
      marker ? [id, `${id}:constructor`, `${id}:instance:pub`] : [],
    )
    if (marker) {
      assert.deepEqual(
        (await build(api, select)).entities.map(e => e.id),
        [],
      )
    } else {
      assert.deepEqual(await build(api, select), expected)
    }

    const {api: withKeep, pipe: keepPipe} = await withdrawnWildcard(t, marker, {'src/keep.ts': 'export const Keep=1'})
    const keepDraw = keepPipe.before(k.MEMBERS, {
      name: 'team/keep-draw',
      run({analysis}) {
        for (const item of analysis.exports) {
          if (item.name === 'Keep' && item.reported) declare(analysis, item, new Map())
        }
      },
    })
    const expectedKeep = await build(withKeep, keepDraw.replace('team/wrap', {name: 'team/publish', run: stripStage().run}))
    assert.deepEqual(
      expectedKeep.entities.map(e => e.id),
      ['ts-api:fixture:.%2Fkeep:Keep'],
    )
    assert.deepEqual(await build(withKeep, keepDraw), expectedKeep)
  }
})

test('post-member draws keep unrefreshed queues and omit members on stable late draws', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  for (const marker of ['', '/** @internal */\n']) {
    const {api, pipe} = await withdrawnWildcard(t, marker)
    for (const target of ['./a', './b']) {
      const unrefreshed = pipe.after(k.MEMBERS, {
        name: 'team/late',
        run({analysis}) {
          for (const item of analysis.exports) {
            if (item.entry.subpath === target && item.reported) declare(analysis, item, new Map())
          }
        },
      })
      const direct = await build(api, unrefreshed.replace('team/wrap', {name: 'team/publish', run: stripStage().run}))
      assert.deepEqual(direct.entities, [])
      assert.deepEqual(await build(api, unrefreshed), direct)
    }

    const refreshedA = pipe.before(k.MEMBERS, {name: 'team/noop', run: () => undefined}).after(k.MEMBERS, {
      name: 'team/late-a',
      run({analysis}) {
        for (const item of analysis.exports) {
          if (item.entry.subpath === './a' && item.reported) declare(analysis, item, new Map())
        }
      },
    })
    const directA = await build(api, refreshedA.replace('team/wrap', {name: 'team/publish', run: stripStage().run}))
    assert.deepEqual(
      directA.entities.map(e => e.id),
      marker ? [] : ['ts-api:fixture:.%2Fa:Sub'],
    )
    assert.deepEqual(await build(api, refreshedA), directA)

    const redrawAfter = pipe.after(k.MEMBERS, {name: 'team/redraw-after', run: ctx => declarations().run(ctx)})
    const directRedraw = await build(api, redrawAfter.replace('team/wrap', {name: 'team/publish', run: stripStage().run}))
    assert.deepEqual(
      directRedraw.entities.map(e => e.id),
      [marker ? 'ts-api:fixture:.%2Fb:Sub' : 'ts-api:fixture:.%2Fa:Sub'],
    )
    assert.deepEqual(await build(api, redrawAfter), directRedraw)
  }

  const singleApi = await replay(t, {
    'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': './src/index.ts', './*': './src/*.ts'}}),
    'src/index.ts': "export {Sub} from '../shared/impl.js'",
    'src/b.ts': "export {Sub} from '../shared/impl.js'",
    'shared/impl.ts': 'export class Sub {pub=1}',
  })
  const base = delegated().after('team/all', {
    name: 'team/withdraw',
    run({analysis}) {
      for (const item of analysis.exports) if (item.entry.subpath === '.') analysis.remove(item.id)
      analysis.exports = analysis.exports.filter(item => item.entry.subpath !== '.')
    },
  })
  const pickB: ApiStage = {
    name: 'team/pick-b',
    run({analysis}) {
      for (const item of analysis.exports) {
        if (item.entry.subpath === './b' && item.reported) declare(analysis, item, new Map())
      }
    },
  }
  const withoutCollect = base.after(k.MEMBERS, pickB)
  const expectedEmpty = await build(singleApi, withoutCollect.replace('team/wrap', {name: 'team/publish', run: stripStage().run}))
  assert.deepEqual(expectedEmpty.entities, [])
  assert.deepEqual(await build(singleApi, withoutCollect), expectedEmpty)

  const withCollect = base
    .before(k.MEMBERS, {
      name: 'team/collect',
      run({analysis}) {
        analysis.exports.filter(item => item.entry.subpath === './b')
      },
    })
    .after(k.MEMBERS, pickB)
  const expectedLate = await build(singleApi, withCollect.replace('team/wrap', {name: 'team/publish', run: stripStage().run}))
  assert.deepEqual(
    expectedLate.entities.map(e => e.id),
    ['ts-api:fixture:.%2Fb:Sub'],
  )
  assert.deepEqual(await build(singleApi, withCollect), expectedLate)
})

test('nested queried receivers follow getters, inline generics and mapped chains without crawling alias siblings', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  for (const [receiver, expr] of [
    ['interface Box<U>{p:U};class O{set box(v:Box<ns.T>){} get box():Box<ns.T>{throw 0}};declare const o:O', 'o.box.p'],
    ["class O{set box(v:Record<'p',ns.T>){} get box():Record<'p',ns.T>{throw 0}};declare const o:O", 'o.box.p'],
    ['interface Box<U>{inner:{p:U}};declare const o:Box<ns.T>', 'o.inner.p'],
    ["declare const c:Record<'a',Record<'p',ns.T>>", 'c.a.p'],
  ] as const) {
    for (const marker of ['', '/** @internal */\n']) {
      const api = await replay(t, {
        'src/impl.ts': 'export interface T{a:number}',
        'src/alt.ts': 'export interface T{b:number}',
        'src/mid.ts': `export * from './alt.js'\n${marker}export {T} from './impl.js'`,
        'src/index.ts': `import * as ns from './mid.js';${receiver};export const y:typeof ${expr}=${expr}`,
      })
      for (const field of ['a', 'b']) {
        const select: ApiStage = {
          name: 'team/field',
          run({analysis}) {
            analysis.exports = analysis.exports.filter(({symbol, declaration, checker}) =>
              Boolean(symbol && declaration && checker.getTypeOfSymbolAtLocation(symbol, declaration).getProperty(field)),
            )
          },
        }
        const direct = defaults().before(k.DECLARATIONS, select)
        const wrapped = direct.replace(k.STRIP_INTERNAL, {name: 'team/wrap', run: ctx => stripStage().run(ctx)})
        const expected = await build(api, direct)
        const published = marker ? 'b' : 'a'
        assert.deepEqual(
          expected.entities.map(e => e.data?.signature),
          field === published ? [`y: { ${published}: number }`] : [],
        )
        if (marker) {
          assert.deepEqual(
            (await build(api, wrapped)).entities.map(e => e.id),
            field === 'a' ? ['ts-api:fixture:.:y'] : [],
          )
        } else {
          assert.deepEqual(await build(api, wrapped), expected)
        }
      }
    }
  }

  for (const source of ['type C={p:{a:number},q:ns.T};declare const c:C', 'interface C{p:{a:number};q:ns.T};declare const c:C']) {
    const api = await replay(t, {
      'src/impl.ts': 'export interface T{a:number}',
      'src/alt.ts': 'export interface T{b:number}',
      'src/mid.ts': "export * from './alt.js'\n/** @internal */\nexport {T} from './impl.js'",
      'src/index.ts': `import * as ns from './mid.js';${source};export const y:typeof c.p=c.p`,
    })
    const expected = await build(api, defaults())
    assert.deepEqual(
      expected.entities.map(e => e.data?.signature),
      ['y: { a: number }'],
    )
    assert.deepEqual(await build(api, delegated()), expected)
  }
})

test('inserted declaration selectors see a promoted wildcard reporter', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const api = await replay(t, {
    'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': './src/index.ts', './*': './src/*.ts'}}),
    'src/index.ts': "export {Sub} from './sub.js'",
    'src/sub.ts': 'export class Sub {x=1}',
  })
  const pipe = defaults().after(k.EXPORTS, {
    name: 'team/drop',
    run({analysis}) {
      analysis.exports = analysis.exports.filter(item => item.entry.subpath !== '.')
    },
  })
  const custom: ApiStage = {
    name: 'team/custom',
    run({analysis}) {
      const surfaces = new Map<string, string>()
      for (const item of analysis.exports) if (item.reported) declare(analysis, item, surfaces)
    },
  }
  const expected = await build(api, pipe.replace(k.DECLARATIONS, custom))
  assert.equal(expected.entities.length, 3)
  assert.deepEqual(await build(api, pipe.without(k.DECLARATIONS).after('team/drop', custom)), expected)
})

test('a source selector can miss a newly visible class behind a strip wrapper', async t => {
  const api = await replay(t, {
    'src/index.ts': "/** @internal */\nexport const Bar=1;export * from './real.js'",
    'src/real.ts': 'export class Bar {prop=1}',
  })
  const k = TYPESCRIPT_PUBLIC_API
  const expected = await build(api, defaults())
  assert.deepEqual(
    expected.entities.map(e => e.id),
    ['ts-api:fixture:.:Bar', 'ts-api:fixture:.:Bar:constructor', 'ts-api:fixture:.:Bar:instance:prop'],
  )
  const strip = stripStage()
  const wrapper: ApiStage = {name: k.STRIP_INTERNAL, run: ctx => strip.run(ctx)}
  assert.deepEqual(await build(api, defaults().replace(k.STRIP_INTERNAL, wrapper)), expected)
  let calls = 0
  const select: ApiStage = {
    name: 'team/select',
    run({analysis}) {
      calls++
      for (const d of analysis.declarations()) if (d.description.structured) drawMembers(analysis, d.entity.id)
    },
  }
  const without = defaults().without(k.MEMBERS)
  const individual: ApiStage = {
    name: 'team/declare',
    run({analysis}) {
      const surfaces = new Map<string, string>()
      for (const item of analysis.exports) declare(analysis, item, surfaces)
    },
  }
  const inserted = without.without(k.DECLARATIONS).after(k.EXPORTS, individual).after(individual.name, select)
  for (const pipe of [defaults().replace(k.MEMBERS, select), without.after(k.DECLARATIONS, select), inserted]) {
    calls = 0
    assert.deepEqual(await build(api, pipe), expected)
    assert.equal(calls, 1)
    assert.deepEqual(
      (await build(api, pipe.replace(k.STRIP_INTERNAL, wrapper))).entities.map(e => e.id),
      ['ts-api:fixture:.:Bar'],
    )
    assert.equal(calls, 2)
    const raw = await build(api, pipe.without(k.STRIP_INTERNAL))
    assert.deepEqual(
      raw.entities.map(e => e.data?.signature),
      ['Bar: 1'],
    )
    assert.deepEqual(await build(api, pipe.replace(k.STRIP_INTERNAL, {name: k.STRIP_INTERNAL, run: () => undefined})), raw)
    assert.equal(calls, 4)
  }
  const wrapped = without.replace(k.STRIP_INTERNAL, wrapper)
  assert.deepEqual(await build(api, wrapped.after(k.STRIP_INTERNAL, select)), expected)
  const observe: ApiStage = {name: 'team/observe', run: () => undefined}
  const onlyClass = await build(api, wrapped)
  const printed = await build(api, wrapped.after(k.DECLARATIONS, printStage()))
  assert.deepEqual(
    printed.entities.map(e => e.id),
    onlyClass.entities.map(e => e.id),
  )
  const shadow = await replay(t, {
    'src/index.ts': "/** @internal */\nexport interface Bar {a:number}; export * from './real.js'",
    'src/real.ts': 'export class Bar {prop=1}',
  })
  const classes = defaults().replace(k.MEMBERS, {
    name: 'team/classes',
    run({analysis}) {
      for (const d of analysis.declarations()) {
        if (d.entity.kind === 'export' && d.description.structured) drawMembers(analysis, d.entity.id)
      }
    },
  })
  assert.deepEqual(await build(shadow, classes), await build(shadow, defaults()))
  assert.deepEqual(
    (await build(shadow, classes.replace(k.STRIP_INTERNAL, wrapper))).entities.map(e => e.id),
    ['ts-api:fixture:.:Bar'],
  )
  const sub = await replay(t, {
    'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': './src/index.ts', './*': './src/*.ts'}}),
    'src/index.ts': "/** @internal */\nexport {Foo} from './sub.js'",
    'src/sub.ts': 'export class Foo {prop=1}',
  })
  const reported = defaults().replace(k.DECLARATIONS, {
    name: 'team/reported',
    run({analysis}) {
      const surfaces = new Map<string, string>()
      for (const item of analysis.exports) if (item.reported) declare(analysis, item, surfaces)
    },
  })
  assert.deepEqual(await build(sub, reported), await build(sub, defaults()))
  assert.deepEqual(
    (await build(sub, reported.replace(k.STRIP_INTERNAL, wrapper))).entities.map(e => e.id),
    [],
  )
  const combined = without.replace(k.DECLARATIONS, {
    name: 'team/both',
    async run(ctx) {
      await individual.run(ctx)
      await select.run(ctx)
    },
  })
  assert.deepEqual(await build(api, combined), expected)
  assert.deepEqual(
    (await build(api, combined.replace(k.STRIP_INTERNAL, wrapper))).entities.map(e => e.id),
    ['ts-api:fixture:.:Bar'],
  )
  for (const [input, nonRoot] of [
    [sub, true],
    [api, false],
  ] as const) {
    const filtered = defaults().replace(k.DECLARATIONS, {
      name: 'team/filter',
      run({analysis}) {
        const surfaces = new Map<string, string>()
        for (const item of analysis.exports) {
          if (nonRoot ? item.reported && item.entry.subpath !== '.' : item.declaration && ts.isClassDeclaration(item.declaration)) {
            declare(analysis, item, surfaces)
          }
        }
      },
    })
    assert.deepEqual(await build(input, filtered), await build(input, defaults()))
    assert.deepEqual(
      (await build(input, filtered.replace(k.STRIP_INTERNAL, wrapper))).entities.map(e => e.id),
      [],
    )
  }
  assert.deepEqual(onlyClass.entities, expected.entities.slice(0, 1))
  assert.deepEqual(await build(api, wrapped.after(k.DECLARATIONS, observe)), onlyClass)
  assert.deepEqual(await build(api, wrapped.after(k.STRIP_INTERNAL, observe)), onlyClass)
})

test('removing a source member does not filter a different member on the published class', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const files = {
    'src/index.ts': "/** @internal */\nexport class Bar { secret=1 }; export * from './real.js'",
    'src/real.ts': "export class Bar { prop='v' }",
  }
  const api = await replay(t, files)
  const ctor = defaults().replace(k.MEMBERS, {
    name: 'team/ctor',
    run({analysis}) {
      for (const d of analysis.declarations()) if (d.description.structured) drawMembers(analysis, d.entity.id)
      for (const m of analysis.members()) if (m.entity.label !== 'constructor') analysis.remove(m.entity.id)
    },
  })
  const strip = stripStage()
  const wrapped = ctor.replace(k.STRIP_INTERNAL, {name: k.STRIP_INTERNAL, run: ctx => strip.run(ctx)})
  const expected = ['ts-api:fixture:.:Bar', 'ts-api:fixture:.:Bar:constructor']
  assert.deepEqual(
    (await build(api, ctor)).entities.map(e => e.id),
    expected,
  )
  assert.deepEqual(
    (await build(api, wrapped)).entities.map(e => e.id),
    [...expected, 'ts-api:fixture:.:Bar:instance:prop'],
  )
  const plain = await replay(t, {...files, 'src/index.ts': "export * from './real.js'"})
  assert.deepEqual(
    (await build(plain, wrapped)).entities.map(e => e.id),
    expected,
  )
})

test('an inserted declaration selector filters the published shape exactly once', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const api = await replay(t, {
    'src/index.ts': "/** @internal */\nexport const Bar=1; export * from './real.js'",
    'src/real.ts': 'export class Bar {prop=1}',
  })
  let calls = 0
  const stage: ApiStage = {
    name: 'team/structured',
    run({analysis}) {
      calls++
      const surfaces = new Map<string, string>()
      for (const item of analysis.exports) declare(analysis, item, surfaces)
      for (const d of analysis.declarations()) if (!d.description.structured) analysis.remove(d.entity.id)
    },
  }
  const result = await build(api, defaults().without(k.DECLARATIONS).after(k.EXPORTS, stage))
  assert.equal(calls, 1)
  assert.deepEqual(result, await build(api, defaults()))
  const strip = stripStage()
  assert.deepEqual(
    (
      await build(
        api,
        defaults()
          .without(k.DECLARATIONS)
          .after(k.EXPORTS, stage)
          .replace(k.STRIP_INTERNAL, {name: 'team/strip', run: ctx => strip.run(ctx)}),
      )
    ).entities.map(e => e.id),
    [],
  )
  assert.equal(calls, 2)
})

test('a selector may remove an unchanged declaration before forwarding strip', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const strip = stripStage()
  for (const kind of ['interface', 'class']) {
    const api = await replay(t, {'src/index.ts': `export ${kind} Empty {}`})
    const selection = defaults().replace(k.MEMBERS, {
      name: 'team/remove',
      run({analysis}) {
        for (const d of analysis.declarations()) {
          drawMembers(analysis, d.entity.id)
          analysis.remove(d.entity.id)
        }
      },
    })
    const wrapped = selection.replace(k.STRIP_INTERNAL, {name: 'team/strip', run: ctx => strip.run(ctx)})
    assert.deepEqual((await build(api, wrapped)).entities, [])
    assert.deepEqual(await build(api, wrapped), await build(api, selection))
  }
})

test('a referenced implementation can privately import a handwritten declaration', async t => {
  for (const ext of ['d.ts', 'ts']) {
    const items = await referencedApi(
      t,
      {
        [`core/src/helper.${ext}`]: 'export interface Helper {x:number}',
        'core/src/impl.ts': "import type {Helper} from './helper.js';export declare const h:Helper;export const v=1",
        'core/src/index.ts': "import {v} from './impl.js';export function ok():number{return v}",
        'web/src/index.ts': "export {ok} from '../../core/src/index.js'",
      },
      ['web'],
    )
    assert.deepEqual(
      items.map(e => [e.id, e.data?.signature]),
      [['ts-api:web:.:ok', 'ok(): number']],
    )
  }
})

test('preserved global scripts retain producer scope under a NodeNext consumer', async t => {
  const files = {
    'core/package.json': JSON.stringify({name: 'core', exports: './src/index.ts'}),
    'core/tsconfig.json': JSON.stringify({
      compilerOptions: {
        module: 'NodeNext',
        moduleDetection: 'legacy',
        target: 'ES2022',
        strict: true,
        composite: true,
        stripInternal: true,
        declaration: true,
        types: [],
        skipLibCheck: true,
        outDir: 'dist',
        rootDir: 'src',
      },
      include: ['src'],
    }),
    'core/src/ambient.ts': 'interface Reg {\n/** @internal */\nsecret:string;ok:boolean}',
    'web/src/index.ts': "export {getReg} from '../../core/src/index.js'",
  }
  const testCase = (keep: boolean) =>
    referencedApi(
      t,
      {
        ...files,
        'core/src/index.ts': `/// <reference path="./ambient.ts"${keep ? ' preserve="true"' : ''} />\nexport declare function getReg(): Reg`,
      },
      ['web'],
    )
  assert.deepEqual(
    (await testCase(true)).map(e => e.data?.signature),
    ['getReg(): Reg'],
  )
  await assert.rejects(testCase(false), /didn't resolve: \x60Reg\x60/u)
})

test('referenced globals require a reachable declaration, not just a producer include', async t => {
  for (const names of [['web'], ['core', 'web']]) {
    const files = {
      'core/src/augment.ts': 'export {}; declare global {interface Reg {\n/** @internal */\n secret:string;ok:boolean}}',
      'core/src/index.ts': 'export declare function getReg(): Reg',
      'web/src/index.ts': "export {getReg} from '../../core/src/index.js'",
    }
    for (const source of [
      files['core/src/index.ts'],
      '/// <reference path="./augment.ts" />\nexport declare function getReg(): Reg',
      "import {helper} from './augment.js';export function getReg(): Reg {void helper;return null!}",
      "/** @internal */\nexport * from './augment.js'\nexport declare function getReg(): Reg",
    ]) {
      await assert.rejects(
        referencedApi(
          t,
          {...files, 'core/src/augment.ts': `export const helper=1;${files['core/src/augment.ts']}`, 'core/src/index.ts': source},
          names,
        ),
        /didn't resolve: \x60Reg\x60/u,
      )
    }
    const linked = await referencedApi(t, {...files, 'core/src/index.ts': `import './augment.js';${files['core/src/index.ts']}`}, names)
    const preserved = await referencedApi(
      t,
      {...files, 'core/src/index.ts': `/// <reference path="./augment.ts" preserve="true" />\n${files['core/src/index.ts']}`},
      names,
    )
    assert.deepEqual(
      preserved.map(e => [e.id, e.data?.signature]),
      linked.map(e => [e.id, e.data?.signature]),
    )
    assert.deepEqual(
      linked.map(e => [e.id, e.data?.signature]),
      names.map(name => [`ts-api:${name}:.:getReg`, name === 'core' ? 'getReg(): { ok: boolean }' : 'getReg(): Reg']),
    )
  }
})

test('replacement stages select only once from newly structured and rehomed exports', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  for (const sources of [
    {'src/index.ts': "/** @internal */\nexport const Bar=1;export * from './real.js'", 'src/real.ts': 'export class Bar {prop=1}'},
    {
      'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': './src/index.ts', './*': './src/*.ts'}}),
      'src/index.ts': "/** @internal */\nexport {Foo} from './sub.js'",
      'src/sub.ts': 'export class Foo {prop=1}',
    },
  ]) {
    const api = await replay(t, sources)
    const expected = await build(api, defaults())
    assert.equal(expected.entities.length, 3)
    for (const name of [k.MEMBERS, 'team/members'] as const) {
      for (const enabled of [true, false]) {
        let calls = 0
        const pipe = defaults().replace(k.MEMBERS, {
          name,
          run({analysis}) {
            calls++
            if (!enabled) return
            for (const d of analysis.declarations()) if (d.description.structured) drawMembers(analysis, d.entity.id)
          },
        })
        const result = await build(api, pipe)
        assert.equal(calls, 1)
        assert.deepEqual(result.entities, enabled ? expected.entities : expected.entities.filter(e => e.kind !== 'member'))
        const raw = await build(api, pipe.without(k.STRIP_INTERNAL))
        assert.deepEqual(await build(api, pipe.replace(k.STRIP_INTERNAL, {name: k.STRIP_INTERNAL, run: () => undefined})), raw)
        assert.equal(calls, 3)
      }
    }
  }
})

test('printing before strip refreshes both stale facts and missing-text limitations', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  for (const base of ["export {Base} from './hidden.js'", 'export class Base {static p=1}']) {
    const api = await replay(t, {
      'src/index.ts': "import {Base} from './barrel.js';export class Sub extends Base {}",
      'src/barrel.ts': `/** @internal */\n${base}\nexport * from './real.js'`,
      'src/hidden.ts': 'export class Base {static p=1}',
      'src/real.ts': "export class Base {static p='v'}",
    })
    const before = await build(api, defaults().after(k.MEMBERS, printStage()))
    const after = await build(api, defaults().after(k.STRIP_INTERNAL, printStage()))
    assert.deepEqual(before, after)
    const prepended = await build(
      api,
      defaults().after(k.MEMBERS, printStage(), {
        name: 'team/limit',
        run({metadata}) {
          metadata.limitations = ['custom', ...[metadata.limitations ?? []].flat()]
        },
      }),
    )
    const notes = [prepended.metadata?.limitations ?? []].flat()
    assert.ok(notes.includes('custom'))
    assert.deepEqual(
      notes.filter(note => note !== 'custom'),
      after.metadata?.limitations,
    )
    assert.match(JSON.stringify(before.entities.find(e => e.label === 'p')?.data?.contract), /static p: string;/u)
  }
})

test('a consumer sees the referenced declaration after a stripped shadow reveals a different base', async t => {
  const files = {
    'packages/core/package.json': JSON.stringify({name: 'core', type: 'module', exports: './src/index.ts'}),
    'packages/web/package.json': JSON.stringify({name: 'web', type: 'module', exports: './src/index.ts'}),
    'packages/core/tsconfig.json': JSON.stringify({
      compilerOptions: {composite: true, declaration: true, stripInternal: true, skipLibCheck: true, types: []},
    }),
    'packages/web/tsconfig.json': JSON.stringify({
      compilerOptions: {declaration: true, stripInternal: false, skipLibCheck: true, types: []},
      references: [{path: '../core'}],
    }),
    'packages/core/src/real.ts': "export class Base {ok='v'}",
    'packages/core/src/barrel.ts': "/** @internal */\nexport class Base {secret=1;ok=2}\nexport * from './real.js'",
    'packages/core/src/index.ts': "import {Base} from './barrel.js';export class Core extends Base {}",
    'packages/web/src/index.ts': "export {Core} from '../../core/src/index.js'",
  }
  for (const names of [['web'], ['core', 'web'], ['web', 'core']]) {
    const api = await replay(t, files, {tsconfigs: names.map(name => `packages/${name}/tsconfig.json`)})
    const {entities} = await build(api, defaults())
    assert.equal(entities.length, names.length * 3)
    for (const name of names) {
      const id = `ts-api:${name}:.:Core:instance:ok`
      assert.equal(entities.find(e => e.id === id)?.data?.signature, 'ok: string')
    }
  }
})

test('a stripping consumer infers return types from its dependency declarations, even through an intermediate project', async t => {
  const project = (dep?: string) =>
    JSON.stringify({
      compilerOptions: {
        composite: true,
        declaration: true,
        stripInternal: true,
        skipLibCheck: true,
        types: [],
        rootDir: 'src',
        outDir: 'dist',
      },
      include: ['src'],
      references: dep ? [{path: `../${dep}`}] : [],
    })
  const manifest = (name: string) => JSON.stringify({name, exports: './src/index.ts'})
  const read = "import {Core} from '../../core/src/index.js'; export function getOk(c:Core){return c.ok}"
  for (const indirect of [false, true]) {
    const api = await replay(
      t,
      {
        'core/package.json': manifest('core'),
        'core/tsconfig.json': project(),
        'core/src/real.ts': "export class Base {ok='v'}",
        'core/src/barrel.ts': "/** @internal */\nexport class Base {ok=2}\nexport * from './real.js'",
        'core/src/index.ts': "import {Base} from './barrel.js';export class Core extends Base {}",
        ...(indirect ? {'mid/package.json': manifest('mid'), 'mid/tsconfig.json': project('core'), 'mid/src/index.ts': read} : {}),
        'web/package.json': manifest('web'),
        'web/tsconfig.json': project(indirect ? 'mid' : 'core'),
        'web/src/index.ts': indirect ? "export {getOk} from '../../mid/src/index.js'" : read,
      },
      {tsconfigs: ['web/tsconfig.json']},
    )
    const expected = await build(api, defaults())
    assert.deepEqual(
      expected.entities.map(e => e.data?.signature),
      ['getOk(c: Core): string'],
    )
    const inspected = await build(
      api,
      defaults().replace(TYPESCRIPT_PUBLIC_API.MEMBERS, {
        name: 'team/inspect',
        run({analysis}) {
          exportsOf(analysis)
        },
      }),
    )
    assert.deepEqual(inspected.entities, expected.entities)
  }
})

async function referencedExtraction(t: TestContext, sources: Record<string, string>, names: string[]) {
  const options = {
    module: 'NodeNext',
    target: 'ES2022',
    strict: true,
    composite: true,
    declaration: true,
    types: [],
    skipLibCheck: true,
    outDir: 'dist',
    rootDir: 'src',
  }
  const api = await replay(
    t,
    {
      'core/package.json': JSON.stringify({name: 'core', type: 'module', exports: './src/index.ts'}),
      'web/package.json': JSON.stringify({name: 'web', type: 'module', exports: './src/index.ts'}),
      'core/tsconfig.json': JSON.stringify({
        compilerOptions: {...options, stripInternal: true, baseUrl: '.', paths: {'#core/*': ['./src/*']}},
        include: ['src'],
      }),
      'web/tsconfig.json': JSON.stringify({compilerOptions: options, include: ['src'], references: [{path: '../core'}]}),
      ...sources,
    },
    {tsconfigs: names.map(name => `${name}/tsconfig.json`)},
  )
  return build(api, defaults())
}

async function referencedApi(t: TestContext, sources: Record<string, string>, names: string[]) {
  return (await referencedExtraction(t, sources, names)).entities
}

test('a referenced declaration can introduce an import absent from the consumer source graph', async t => {
  // The augmentation makes tsc emit item: import("./other.js").Extra even without a source import.
  for (const direct of [false, true]) {
    const files = {
      'core/src/other.ts': 'export interface Extra {ok:string}',
      'core/src/augment.ts': "import {Extra} from './other.js'; declare global { interface Reg { item: Extra } }",
      'core/src/index.ts': `${
        direct ? "import './other.js';" : ''
      }declare global { interface Reg {} }; function all(): {[K in keyof Reg]: Reg[K]} { return null! }; export const items = all()`,
      'web/src/index.ts': "export {items} from '../../core/src/index.js'",
    }
    for (const names of [['web'], ['web', 'core'], ['core', 'web']]) {
      const entities = await referencedApi(t, files, names)
      assert.equal(entities.length, names.length)
      assert.equal(entities.find(e => e.id === 'ts-api:web:.:items')?.data?.signature, 'items: { item: Extra }')
    }
  }
})

test('an unbuilt project output redirects to the same fatal emit as its source', async t => {
  for (const entry of ['dist/index.js', 'src/index.js']) {
    const files = {
      'core/src/types.ts': 'interface Hidden {ok:string}; export declare const local:Hidden',
      'core/src/index.ts': "export {broken} from './broken.js'",
      'core/src/broken.ts': "import {local} from './types.js'; export function broken(){return local}",
      'web/src/index.ts': `import {broken} from '../../core/${entry}'; export function ok(){return broken().ok}`,
    }
    await assert.rejects(referencedApi(t, files, ['web']), /Incomplete declaration emit: TS4058/u)
    const visible = await referencedApi(t, {...files, 'core/src/types.ts': `export ${files['core/src/types.ts']}`}, ['web'])
    assert.deepEqual(
      visible.map(e => e.data?.signature),
      ['ok(): string'],
    )
  }
})

test('renaming the built-in member pass preserves the source view of completed draws', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const api = await replay(t, {'src/index.ts': '/** @internal */\nexport class Secret {}\nexport class Client {}'})
  const stage: ApiStage = {name: 'team/members', run: members().run}
  const expected = await build(api, defaults())
  for (const pipe of [defaults().replace(k.MEMBERS, stage), defaults().without(k.MEMBERS).after(k.DECLARATIONS, stage)]) {
    const seen: string[] = []
    const observed = pipe.before(k.STRIP_INTERNAL, {
      name: 'team/observe',
      run({analysis}) {
        seen.push(...analysis.entities().map(e => e.label))
      },
    })
    assert.deepEqual(await build(api, observed), expected)
    assert.deepEqual(seen, ['Secret', 'Client', 'constructor', 'constructor'])
  }
})

test('a referenced declaration follows its own paths to fatal emit diagnostics', async t => {
  // A same-file private type is nameable. The non-exported constructor must live in a different file for TS4020.
  for (const path of ['#core/real.js', './real.js']) {
    const files = {
      'core/src/types.ts': 'interface Ctor {new():{ok:string}}; export declare const Local:Ctor',
      'core/src/real.ts': "import {Local} from './types.js'; function make(){let c;c=Local;return c}; export class Base extends make(){}",
      'core/src/index.ts': `import {Base} from '${path}'; export class Core extends Base {}`,
      'web/src/index.ts': "import {Core} from '../../core/src/index.js'; export function ok() { return new Core().ok }",
    }
    for (const names of [['web'], ['web', 'core'], ['core', 'web']]) {
      await assert.rejects(referencedApi(t, files, names), /Incomplete declaration emit: TS4020/u)
    }
    const visible = await referencedApi(t, {...files, 'core/src/types.ts': `export ${files['core/src/types.ts']}`}, ['web'])
    assert.deepEqual(
      visible.map(e => e.data?.signature),
      ['ok(): string'],
    )
  }
})

test('aliased declaration edges keep their owner through handwritten and non-stripping bridges', async t => {
  for (const middle of [false, true]) {
    for (const path of ['#bridge/', './']) {
      const owner = middle ? 'mid' : 'core'
      const ownerConfig = JSON.stringify({
        compilerOptions: {
          composite: true,
          declaration: true,
          strict: true,
          stripInternal: !middle,
          types: [],
          skipLibCheck: true,
          module: 'NodeNext',
          baseUrl: '.',
          paths: {'#bridge/*': ['./src/*']},
        },
        include: ['src'],
        references: middle ? [{path: '../core'}] : [],
      })
      const files = {
        'core/src/types.ts': 'interface Ctor {new():{ok:string}}; export declare const Local:Ctor',
        'core/src/real.ts': "import {Local} from './types.js'; function make(){let c;c=Local;return c}; export class Base extends make(){}",
        'core/src/index.ts': middle ? "export {Base} from './real.js'" : "export {Base} from './bridge.js'",
        ...(middle
          ? {
              'mid/package.json': JSON.stringify({name: 'mid', type: 'module', exports: './src/index.ts'}),
              'mid/src/index.ts': `export {Base} from '${path}bridge.js'`,
              'mid/src/bridge.ts': "export {Base} from '../../core/src/index.js'",
              'web/tsconfig.json': JSON.stringify({
                compilerOptions: {module: 'NodeNext', types: [], skipLibCheck: true},
                include: ['src'],
                references: [{path: '../mid'}],
              }),
            }
          : {'core/src/bridge.d.ts': `export {Base} from '${path}real.js'`}),
        [`${owner}/tsconfig.json`]: ownerConfig,
        'web/src/index.ts': `import {Base} from '../../${owner}/src/index.js'; export function ok(){return new Base().ok}`,
      }
      await assert.rejects(referencedApi(t, files, ['web']), /Incomplete declaration emit: TS4020/u)
    }
  }
})

test('a callable member reached only through declaration emit still breaks its consumer when removed', async t => {
  const caller = `import {items} from '${PACKAGE}'; const call:string=items(); const property:string=items.ok`
  const id = 'ts-api:web:.:items:static:ok'
  // The augmentation makes tsc name Extra through import('./other.js') even without a source import.
  const extra = (keep: boolean) => `export type Extra = {
   (): string
   ${keep ? 'ok: string' : ''}
 }`
  for (const keep of [true, false]) {
    const root = scratch(t, 'consumer-')
    writeFiles(root, {'index.d.ts': "export declare const items: import('./other.js').Extra", 'other.d.ts': extra(keep)})
    const revision = new Revision(root, {'.': 'index.d.ts'})
    assert.deepEqual(
      revision.errors(caller).map(e => e.code),
      keep ? [] : [2339],
    )
  }
  for (const direct of [false, true]) {
    const revision = (keep: boolean) =>
      referencedExtraction(
        t,
        {
          'core/src/other.ts': extra(keep),
          'core/src/augment.ts': "import {Extra} from './other.js'; declare global { interface Reg { item: Extra } }",
          'core/src/index.ts': `${direct ? "import './other.js';" : ''}declare global { interface Reg {} }; function all(): {[K in keyof Reg]: Reg[K]} { return null! }; export const items = all().item`,
          'web/src/index.ts': "export {items} from '../../core/src/index.js'",
        },
        ['web'],
      )
    const before = await revision(true)
    // Re-extract the same source with this reader before testing the actual removal.
    assert.deepEqual(await verdict(before, await revision(true)), {changed: 0, levels: {}})
    const after = await revision(false)
    assert.deepEqual(await verdict(before, after), {changed: 2, levels: {[id]: 'breaking'}})
    assert.deepEqual(before.entities.find(e => e.id === id)?.evidence, [
      {kind: 'typescript', source: 'core/src/other.ts', location: {line: 3, column: 4}},
    ])
    assert.deepEqual(
      after.entities.map(e => e.id),
      ['ts-api:web:.:items'],
    )
  }
})

test('extra declaration roots never take ownership from a package with different compiler options', async t => {
  const options = {module: 'NodeNext', target: 'ES2022', declaration: true, types: [], skipLibCheck: true, outDir: 'dist'}
  for (const names of [
    ['web', 'core'],
    ['core', 'web'],
  ]) {
    const referenced = await referencedApi(
      t,
      {
        'core/src/index.ts': 'export function get(): string | undefined { return undefined }',
        'web/src/index.ts': "export {get} from '../../core/src/index.js'",
        'web/tsconfig.json': JSON.stringify({compilerOptions: options, include: ['src'], references: [{path: '../core'}]}),
      },
      names,
    )
    assert.deepEqual(
      referenced.map(e => [e.id, e.data?.signature]),
      [
        ['ts-api:core:.:get', 'get(): string | undefined'],
        ['ts-api:web:.:get', 'get(): string'],
      ],
    )

    // Without references, web emits a stripped copy but core still publishes the member.
    const shared = await referencedApi(
      t,
      {
        'core/src/index.ts': 'export class Helper {\n/** @internal */ secret = 1; ok = 2 }',
        'web/src/index.ts': "import {Helper} from '../../core/src/index.js'; export const a = new Helper()",
        'core/tsconfig.json': JSON.stringify({compilerOptions: options, include: ['src']}),
        'web/tsconfig.json': JSON.stringify({compilerOptions: {...options, stripInternal: true}, include: ['src']}),
      },
      names,
    )
    assert.deepEqual(
      shared.map(e => [e.id, e.data?.signature]),
      [
        ['ts-api:core:.:Helper', 'class Helper'],
        ['ts-api:core:.:Helper:constructor', 'new (): Helper'],
        ['ts-api:core:.:Helper:instance:ok', 'ok: number'],
        ['ts-api:core:.:Helper:instance:secret', 'secret: number'],
        ['ts-api:web:.:a', 'a: Helper'],
      ],
    )
  }
})

test('manual draws follow their queue reporters unless explicitly overridden', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const api = await replay(t, {
    'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': './src/index.ts', './*': './src/*.ts'}}),
    'src/index.ts': "/** @internal */\nexport {A} from './sub.js'",
    'src/sub.ts': 'export const A=1',
  })
  const stage = stripStage()
  const wrap: ApiStage = {name: 'team/wrap', run: ctx => stage.run(ctx)}
  const expected = await build(api, defaults())
  assert.deepEqual(
    expected.entities.map(e => e.id),
    ['ts-api:fixture:.%2Fsub:A'],
  )
  assert.deepEqual(await build(api, defaults().replace(k.STRIP_INTERNAL, wrap)), expected)
  for (const suppress of [true, false]) {
    const pipe = defaults().replace(k.DECLARATIONS, {
      name: 'team/manual',
      run({analysis}) {
        const surfaces = new Map<string, string>()
        for (const item of analysis.exports) declare(analysis, suppress ? {...item, reported: false} : item, surfaces)
      },
    })
    const direct = await build(api, pipe)
    assert.deepEqual(direct.entities, suppress ? [] : expected.entities)
    assert.deepEqual(await build(api, pipe.replace(k.STRIP_INTERNAL, wrap)), direct)
  }
})

test('a renamed declarations pass can still publish without a members slot', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const source = {
    'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': {import: './src/a.ts', require: './src/b.ts'}}}),
    'src/a.ts': 'export interface Foo {\n/** @internal */\nx:number\n}',
    'src/b.ts': 'export interface Foo {}',
  }
  const api = await replay(t, source)
  const real = await replay(t, {...source, 'src/a.ts': 'export interface Foo {x:number}'})
  const d: ApiStage = {name: 'team/declare', run: declarations().run}
  const base = defaults().without(k.MEMBERS)
  const expected = await build(api, base)
  assert.equal(expected.entities.length, 1)
  for (const pipe of [base.replace(k.DECLARATIONS, d), base.without(k.DECLARATIONS).after(k.EXPORTS, d)]) {
    const forward = pipe.without(k.STRIP_INTERNAL).after(d.name, {name: 'team/forward', run: ctx => stripStage().run(ctx)})
    await assert.rejects(build(real, forward), /Conflicting public exports/u)
    assert.deepEqual(await build(api, forward), expected)
  }
})

for (const pass of ['exports', 'declarations']) {
  test(`a renamed ${pass} pass preserves source-based removal after completed draws`, async t => {
    const k = TYPESCRIPT_PUBLIC_API
    const isExports = pass === 'exports'
    const slot = isExports ? k.EXPORTS : k.DECLARATIONS
    const prior = isExports ? k.ENTRIES : k.EXPORTS
    const stage: ApiStage = {name: 'team/renamed', run: isExports ? exportsStage().run : declarations().run}
    for (const hidden of [false, true]) {
      const prefix = hidden ? '/** @internal */\nexport class Secret {}\n' : ''
      const api = await replay(t, {'src/index.ts': `${prefix}export class Client {}`})
      for (const pipe of [defaults(), defaults().replace(slot, stage), defaults().without(slot).after(prior, stage)]) {
        let calls = 0
        const observed = pipe.after(k.ENTRIES, {name: 'team/entries', run: () => undefined}).before(k.STRIP_INTERNAL, {
          name: 'team/filter',
          run({analysis}) {
            calls++
            const rows = analysis.entities()
            if (rows.some(e => e.label === 'Secret')) for (const row of rows) if (row.label === 'Client') analysis.remove(row.id)
          },
        })
        const result = await build(api, observed)
        assert.equal(calls, 1)
        assert.deepEqual(
          result.entities.map(e => e.label),
          hidden ? [] : ['Client', 'constructor'],
        )
      }
    }
  })
}

for (const order of ['before', 'after'] as const) {
  test(`a renamed pass ${order} a declaration replacement preserves its published selection`, async t => {
    const k = TYPESCRIPT_PUBLIC_API
    const extra: ApiStage = {name: 'team/declare', run: declarations().run}
    const select: ApiStage = {
      name: 'team/select',
      run({analysis, graph}) {
        for (const entry of analysis.exports) graph.draw({id: `team:${entry.name}`, kind: 'doc', label: entry.name})
      },
    }
    const pipe = defaults()[order](k.DECLARATIONS, extra).replace(k.DECLARATIONS, select)
    for (const hidden of [true, false]) {
      const prefix = hidden ? '/** @internal */\n' : ''
      const api = await replay(t, {'src/index.ts': `${prefix}export class Secret {}\nexport class Client {}`})
      const {entities} = await build(api, pipe)
      const selected = entities.filter(e => e.kind === 'doc').map(e => e.id)
      assert.deepEqual(selected, hidden ? ['team:Client'] : ['team:Client', 'team:Secret'])
    }
  })
}

test('a selector after extra exports sees the published API even with a later observer', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const extra: ApiStage = {name: 'team/exports', run: exportsStage().run}
  const select: ApiStage = {
    name: 'team/select',
    run({analysis, graph}) {
      for (const entry of analysis.exports) graph.draw({id: `team:${entry.name}`, kind: 'doc', label: entry.name})
    },
  }
  const observer: ApiStage = {name: 'team/observe', run: () => undefined}
  const base = defaults().before(k.EXPORTS, extra, select)
  const pipelines = {
    noObserver: base,
    single: base.without(k.EXPORTS).before(k.STRIP_INTERNAL, observer),
    atSlot: defaults().before(k.EXPORTS, extra).replace(k.EXPORTS, select).before(k.STRIP_INTERNAL, observer),
    duplicate: base.before(k.STRIP_INTERNAL, observer),
    replaced: defaults().without(k.DECLARATIONS).before(k.EXPORTS, extra, select, declarations()).replace(k.EXPORTS, observer),
  }
  for (const hidden of [false, true]) {
    const prefix = hidden ? '/** @internal */\n' : ''
    const api = await replay(t, {'src/index.ts': `${prefix}export class Secret {}\nexport class Client {}`})
    for (const [name, pipe] of Object.entries(pipelines)) {
      const {entities} = await build(api, pipe)
      const selected = entities.filter(e => e.kind === 'doc').map(e => e.id)
      assert.deepEqual(selected, hidden ? ['team:Client'] : ['team:Client', 'team:Secret'], name)
    }
  }
})

test('a strip forwarder in the members slot can reconcile a completed extra members pass', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const extra: ApiStage = {name: 'team/members', run: members().run}
  const forward: ApiStage = {name: 'team/forward', run: ctx => stripStage().run(ctx)}
  const base = defaults().without(k.STRIP_INTERNAL)
  const after = base.after(k.MEMBERS, forward)
  const replaced = base.before(k.MEMBERS, extra).replace(k.MEMBERS, forward)
  const files = {
    'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': {import: './src/a.ts', require: './src/b.ts'}}}),
    'src/b.ts': 'export interface Foo {}',
  }
  const real = await replay(t, {...files, 'src/a.ts': 'export interface Foo {x:number}'})
  for (const pipe of [after, replaced]) await assert.rejects(build(real, pipe), /Conflicting public exports/u)
  const api = await replay(t, {...files, 'src/a.ts': 'export interface Foo {\n/** @internal */\nx:number\n}'})
  const expected = await build(api, after)
  assert.equal(expected.entities.length, 1)
  assert.deepEqual(await build(api, replaced), expected)
})

for (const mode of ['queue', 'draw', 'replace']) {
  test(`a manual export survives a known strip: ${mode}`, async t => {
    const k = TYPESCRIPT_PUBLIC_API
    const manual: ApiStage = {
      name: 'team/manual',
      run({analysis: api}) {
        const entry = api.entries[0]
        const program = api.analysis.project.programs[0]
        assert.ok(entry && program)
        const checker = program.getTypeChecker()
        const file = program.getSourceFiles().find(x => /index\.(?:d\.)?ts$/u.test(x.fileName))
        assert.ok(file)
        const moduleSymbol = checker.getSymbolAtLocation(file)
        assert.ok(moduleSymbol)
        const symbol = checker.getExportsOfModule(moduleSymbol).find(x => x.name === 'Client')
        assert.ok(symbol?.valueDeclaration)
        const item = {
          entry,
          id: 'ts-api:fixture:.:Client',
          name: 'Client',
          checker,
          symbol,
          declaration: symbol.valueDeclaration,
          reported: true,
        }
        api.exports = [item]
        if (mode === 'draw') declare(api, item, new Map())
      },
    }
    let pipe = defaults().without(k.EXPORTS).before(k.DECLARATIONS, manual)
    if (mode === 'draw') pipe = defaults().without(k.EXPORTS).without(k.DECLARATIONS).before(k.MEMBERS, manual)
    if (mode === 'replace') pipe = defaults().replace(k.EXPORTS, manual)
    for (const strip of [false, true]) {
      const api = await replay(t, {'src/index.ts': 'export class Client {}', 'tsconfig.json': config(strip)})
      const expected = await build(api, defaults())
      assert.equal(expected.entities.length, 2)
      assert.deepEqual(
        (await build(api, pipe)).entities.map(e => e.id),
        expected.entities.map(e => e.id),
      )
    }
  })
}

for (const pass of [declarations(), members()]) {
  test(`a forwarded strip before trailing ${pass.name} is independent of a final observer`, async t => {
    const k = TYPESCRIPT_PUBLIC_API
    const forward: ApiStage = {name: 'team/forward', run: ctx => stripStage().run(ctx)}
    const extra: ApiStage = {name: 'team/extra', run: pass.run}
    const base = defaults().without(k.STRIP_INTERNAL).after(k.MEMBERS, forward)
    const tail = base.after(forward.name, extra)
    const observed = tail.after(extra.name, {name: 'team/observe', run: () => undefined})
    const files = {
      'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': {import: './src/a.ts', require: './src/b.ts'}}}),
      'src/b.ts': 'export interface Foo {}',
    }
    const real = await replay(t, {...files, 'src/a.ts': 'export interface Foo {x:number}'})
    for (const pipe of [base, observed, tail]) await assert.rejects(build(real, pipe), /Conflicting public exports/u)
    const api = await replay(t, {...files, 'src/a.ts': 'export interface Foo {\n/** @internal */\nx:number\n}'})
    const expected = await build(api, base)
    assert.deepEqual(
      expected.entities.map(e => e.label),
      ['Foo'],
    )
    for (const pipe of [observed, tail]) assert.deepEqual(await build(api, pipe), expected)
  })
}

function manualLifecycleStage(action: 'select' | 'queue' | 'draw'): ApiStage {
  return {
    name: 'team/manual',
    run({analysis: api, graph}) {
      const program = api.analysis.project.programs[0]
      assert.ok(program)
      const checker = program.getTypeChecker()
      const surfaces = new Map<string, string>()
      api.exports = []
      for (const [index, entry] of api.entries.entries()) {
        const base = index === 0 ? '/index' : '/other'
        const file = program.getSourceFiles().find(x => x.fileName.endsWith(`${base}.ts`) || x.fileName.endsWith(`${base}.d.ts`))
        assert.ok(file)
        const mod = checker.getSymbolAtLocation(file)
        assert.ok(mod)
        for (const symbol of checker.getExportsOfModule(mod)) {
          const name = symbol.name
          if (action === 'select') {
            graph.draw({id: `team:${name}`, kind: 'doc', label: name})
            continue
          }
          const declaration = symbol.valueDeclaration ?? symbol.declarations?.[0]
          assert.ok(declaration)
          const item = {entry, id: `ts-api:fixture:.:${name}`, name, checker, symbol, declaration, reported: true}
          api.exports.push(item)
          if (action === 'draw') declare(api, item, surfaces)
        }
      }
    },
  }
}

test('publication lifecycle: replacement selectors see only emitted symbols without an exports slot', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const select = manualLifecycleStage('select')
  const base = defaults().without(k.EXPORTS)
  for (const strip of [false, true]) {
    const api = await replay(t, {
      'tsconfig.json': config(strip),
      'src/index.ts': '/** @internal */\nexport class Secret {}\nexport class Client {}',
    })
    for (const pipe of [base.replace(k.DECLARATIONS, select), base.without(k.DECLARATIONS).replace(k.MEMBERS, select)]) {
      const result = await build(api, pipe)
      assert.deepEqual(result.entities.map(x => x.id).toSorted(), strip ? ['team:Client'] : ['team:Client', 'team:Secret'])
    }
  }
})

test('publication lifecycle: inspecting exports never resets completed manual draws', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const pipe = defaults().without(k.EXPORTS).before(k.DECLARATIONS, manualLifecycleStage('queue'))
  const api = await replay(t, {'src/index.ts': 'export class Client {}'})
  for (const phase of [k.MEMBERS, k.STRIP_INTERNAL]) {
    const counts: number[] = []
    const inspect: ApiStage = {
      name: 'team/inspect',
      run({analysis}) {
        counts.push(analysis.entities().length)
        exportsOf(analysis)
        counts.push(analysis.entities().length)
      },
    }
    const result = await build(api, pipe.after(phase, inspect))
    assert.deepEqual(counts, [2, 2])
    assert.equal(result.entities.length, 2)
  }
})

function manualPipelines() {
  const k = TYPESCRIPT_PUBLIC_API
  const base = defaults().without(k.EXPORTS)
  return {
    queue: base.before(k.DECLARATIONS, manualLifecycleStage('queue')),
    draw: base.without(k.DECLARATIONS).before(k.MEMBERS, manualLifecycleStage('draw')),
    custom: base.replace(k.DECLARATIONS, manualLifecycleStage('draw')),
  }
}

test('publication lifecycle: manual stages cannot bypass an incomplete declaration emit', async t => {
  const files = {'src/types.ts': 'interface Ctor {new():{p:number}}; export declare const Local:Ctor'}
  const derived = {
    ...files,
    'src/index.ts': "import {Local} from './types.js'; function make(){let c;c=Local;return c}; export class Sub extends make(){}",
  }
  // Only strict inference retains the private constructor type across the local assignment.
  const bad = await replay(t, {...derived, 'tsconfig.json': config(true, true)})
  const loose = await replay(t, {...derived, 'tsconfig.json': config(true, false)})
  const good = await replay(t, {...files, 'tsconfig.json': config(true, true), 'src/index.ts': 'export class Sub {}'})
  for (const [name, pipe] of Object.entries({normal: defaults(), ...manualPipelines()})) {
    assert.equal((await build(good, pipe)).entities.length, 2, name)
    assert.ok(
      (await build(loose, pipe)).entities.some(e => e.label === 'Sub'),
      name,
    )
    await assert.rejects(build(bad, pipe), /TS4020/u, name)
  }
})

test('publication lifecycle: conditional surfaces survive custom and reordered passes', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const f: ApiStage = {name: 'team/forward', run: ctx => stripStage().run(ctx)}
  const d: ApiStage = {name: 'team/d', run: declarations().run}
  const m: ApiStage = {name: 'team/m', run: members().run}
  const observe: ApiStage = {name: 'team/observe', run: () => undefined}
  const custom: ApiStage = {
    name: 'team/custom',
    run({analysis}) {
      const surfaces = new Map<string, string>()
      for (const item of analysis.exports) declare(analysis, item, surfaces)
    },
  }
  const collect: ApiStage = {
    name: 'team/collect',
    run({analysis}) {
      analysis.exports = exportsOf(analysis)
    },
  }
  const base = defaults().without(k.STRIP_INTERNAL)
  const noM = base.without(k.MEMBERS).after(k.DECLARATIONS, f)
  const noD = base.without(k.DECLARATIONS).after(k.EXPORTS, custom).after(k.MEMBERS, f)
  const pipes = {
    ...manualPipelines(),
    early: noM.before(k.DECLARATIONS, m),
    noM,
    noD,
    tailM: noM.after(f.name, m),
    observedM: noM.after(f.name, m, observe),
    tailD: noD.after(f.name, d),
    observedD: noD.after(f.name, d, observe),
    collected: base.without(k.DECLARATIONS).before(k.EXPORTS, collect, declarations()).replace(k.EXPORTS, observe).after(k.MEMBERS, f),
  }
  const files = {
    'package.json': JSON.stringify({
      name: 'fixture',
      type: 'module',
      exports: {'.': {import: './src/index.ts', require: './src/other.ts'}},
    }),
    'src/other.ts': 'export interface Foo {}',
  }
  const hidden = await replay(t, {...files, 'src/index.ts': 'export interface Foo {\n/** @internal */\nx:number\n}'})
  const visible = await replay(t, {...files, 'src/index.ts': 'export interface Foo {\n/** @public */\nx:number\n}'})
  for (const [name, pipe] of Object.entries(pipes)) {
    await assert.rejects(build(visible, pipe), (error: unknown) => {
      assert.ok(error instanceof Error)
      const conflict = error.name === 'StageFailure' && error.cause instanceof Error ? error.cause : error
      assert.match(conflict.message, /Conflicting public exports/u, name)
      return true
    })
    assert.deepEqual(
      (await build(hidden, pipe)).entities.map(e => e.label),
      ['Foo'],
      name,
    )
  }
})

test('publication lifecycle: a failed explicit strip replacement stops subsequent observers', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const trace: string[] = []
  const noop: ApiStage = {
    name: 'team/noop',
    run() {
      trace.push('noop')
    },
  }
  const post: ApiStage = {
    name: 'team/post',
    run() {
      trace.push('post')
    },
  }
  const pipe = defaults().replace(k.STRIP_INTERNAL, noop).after(noop.name, post)
  const files = {
    'package.json': JSON.stringify({
      name: 'fixture',
      type: 'module',
      exports: {'.': {import: './src/index.ts', require: './src/other.ts'}},
    }),
    'src/index.ts': 'export const Foo=1',
  }
  const api = await replay(t, {...files, 'src/other.ts': 'export const Foo=2'})
  await assert.rejects(build(api, pipe), /Conflicting public exports/u)
  assert.deepEqual(trace, ['noop'])
  trace.length = 0
  await build(await replay(t, {...files, 'src/other.ts': 'export const Foo=1'}), pipe)
  assert.deepEqual(trace, ['noop', 'post'])
})

test('a throwing hook before a known strip reports the hook failure, not an unverified conflict', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const api = await replay(t, {
    'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': {import: './src/a.ts', require: './src/b.ts'}}}),
    'src/a.ts': 'export interface Foo {\n/** @internal */\nx:number\n}',
    'src/b.ts': 'export interface Foo {}',
  })
  const cause = new Error('boom')
  const broken: ApiStage = {
    name: 'team/fail',
    run() {
      throw cause
    },
  }
  const observed = defaults().before(k.STRIP_INTERNAL, {name: 'team/observe', run: () => undefined})
  assert.equal((await build(api, observed)).entities.length, 1)
  for (const pipe of [
    defaults().before(k.DECLARATIONS, broken),
    defaults().without(k.MEMBERS).before(k.STRIP_INTERNAL, broken),
    defaults().before(k.STRIP_INTERNAL, broken),
  ]) {
    await assert.rejects(build(api, pipe), {name: 'StageFailure', message: 'Stage "team/fail" failed', cause})
  }
})

test('a throwing strip replacement preserves a pending conflict and its cause', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const api = await replay(t, {
    'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': {import: './src/a.ts', require: './src/b.ts'}}}),
    'src/a.ts': 'export const Foo=1',
    'src/b.ts': 'export const Foo=2',
  })
  const cause = new Error('callback')
  const broken: ApiStage = {
    name: 'team/fail',
    run() {
      throw cause
    },
  }
  for (const pipe of [defaults().without(k.STRIP_INTERNAL).after(k.MEMBERS, broken), defaults().replace(k.STRIP_INTERNAL, broken)]) {
    await assert.rejects(build(api, pipe), {message: /Conflicting public exports/u, cause})
  }
})

test('a slotless strip after declarations can settle a conflict without a members pass', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const source = {
    'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': {import: './src/a.ts', require: './src/b.ts'}}}),
    'src/a.ts': 'export interface Foo {\n/** @internal */\nx:number\n}',
    'src/b.ts': 'export interface Foo {}',
  }
  const api = await replay(t, source)
  const direct = defaults().without(k.MEMBERS)
  const pipe = direct.without(k.STRIP_INTERNAL).after(k.DECLARATIONS, {name: 'team/publish', run: ctx => stripStage().run(ctx)})
  const expected = await build(api, direct)
  assert.equal(expected.entities.length, 1)
  await assert.rejects(
    build(await replay(t, {...source, 'src/a.ts': 'export interface Foo {x:number}'}), pipe),
    /Conflicting public exports/u,
  )
  assert.deepEqual(await build(api, pipe), expected)
})

test('publication lifecycle: pre-entry stages wait for discovered entries before publishing', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const m: ApiStage = {name: 'team/m', run: members().run}
  const d: ApiStage = {name: 'team/d', run: declarations().run}
  const ex: ApiStage = {name: 'team/e', run: exportsStage().run}
  const f: ApiStage = {name: 'team/f', run: ctx => stripStage().run(ctx)}
  const dep = "import {Local} from './types.js'; function make(){let c;c=Local;return c}; export class Sub extends make(){}"
  const types = 'interface Ctor {new():{p:number}}; export declare const Local:Ctor'
  const bad = await replay(t, {
    'tsconfig.json': config(true, true),
    'src/index.ts': "export {Sub} from './dep.js'",
    'src/dep.ts': dep,
    'src/types.ts': types,
  })
  const loose = await replay(t, {
    'tsconfig.json': config(true, false),
    'src/index.ts': "export {Sub} from './dep.js'",
    'src/dep.ts': dep,
    'src/types.ts': types,
  })
  const rootBad = await replay(t, {'tsconfig.json': config(true, true), 'src/index.ts': dep, 'src/types.ts': types})
  const valid = await replay(t, {
    'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': './src/index.ts', './other': './src/other.ts'}}),
    'tsconfig.json': JSON.stringify({
      compilerOptions: {module: 'NodeNext', target: 'ES2022', strict: true, stripInternal: true, declaration: true, skipLibCheck: true},
      files: ['src/index.ts'],
    }),
    'src/index.ts': "/** @internal */\nexport * from './other.js'\nexport const a=1",
    'src/other.ts': 'export const b=2',
  })
  const base = defaults()
  const pipes = {
    normal: base,
    after: base.after(k.ENTRIES, m),
    beforeM: base.before(k.ENTRIES, m),
    beforeD: base.before(k.ENTRIES, d),
    beforeE: base.before(k.ENTRIES, ex),
    beforeF: base.without(k.STRIP_INTERNAL).before(k.ENTRIES, f),
  }
  for (const [name, pipe] of Object.entries(pipes)) {
    const selected = pipe.replace(k.DECLARATIONS, manualLifecycleStage('select'))
    await assert.rejects(build(bad, selected), /TS4020/u, name)
    assert.deepEqual(
      (await build(loose, selected)).entities.map(e => e.id),
      ['team:Sub'],
      name,
    )
    await assert.rejects(build(rootBad, pipe), /TS4020/u, name)
    assert.deepEqual(
      (await build(valid, pipe)).entities.map(e => e.id),
      ['ts-api:fixture:.%2Fother:b', 'ts-api:fixture:.:a'],
      name,
    )
  }
})

test('publication lifecycle: deadline callbacks can draw and forward strip in one stage', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const f: ApiStage = {name: 'team/f', run: ctx => stripStage().run(ctx)}
  const d: ApiStage = {name: 'team/d', run: declarations().run}
  const wrap: ApiStage = {
    name: 'team/wrap',
    async run(ctx) {
      await declarations().run(ctx)
      await stripStage().run(ctx)
    },
  }
  const both: ApiStage = {
    name: 'team/both',
    async run(ctx) {
      const surfaces = new Map<string, string>()
      for (const item of ctx.analysis.exports) declare(ctx.analysis, item, surfaces)
      await stripStage().run(ctx)
    },
  }
  const base = defaults()
  const slotless = base.without(k.STRIP_INTERNAL)
  const none = base.without(k.DECLARATIONS).without(k.MEMBERS)
  const first = slotless.after(k.ENTRIES, f)
  const pipes = {
    twice: first.after(k.MEMBERS, {name: 'team/f2', run: f.run}),
    wrap: base.without(k.DECLARATIONS).replace(k.STRIP_INTERNAL, wrap),
    late: slotless.without(k.DECLARATIONS).after(k.MEMBERS, wrap),
    both: none.replace(k.STRIP_INTERNAL, both),
    slotless: none.without(k.STRIP_INTERNAL).after(k.EXPORTS, both),
    split: none.without(k.STRIP_INTERNAL).after(k.EXPORTS, d, f),
  }
  const files = {
    'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': {import: './src/index.ts', require: './src/b.ts'}}}),
    'src/b.ts': 'export interface Foo {}',
  }
  const hidden = await replay(t, {...files, 'src/index.ts': 'export interface Foo {\n/** @internal */\nx:number\n}'})
  const visible = await replay(t, {...files, 'src/index.ts': 'export interface Foo {\n/** @public */\nx:number\n}'})
  for (const [name, pipe] of Object.entries(pipes)) {
    await assert.rejects(build(visible, pipe), /Conflicting public exports/u, name)
    assert.deepEqual(
      (await build(hidden, pipe)).entities.map(e => [e.id, e.data?.signature]),
      [['ts-api:fixture:.:Foo', 'interface Foo']],
      name,
    )
  }
})

test('publication lifecycle: wrapped strip without prior draws still installs the declaration view', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const f: ApiStage = {name: 'team/f', run: ctx => stripStage().run(ctx)}
  const select: ApiStage = {
    name: 'team/select',
    run({analysis, graph}) {
      for (const item of exportsOf(analysis)) graph.draw({id: `team:${item.name}`, kind: 'doc', label: item.name})
    },
  }
  const source = {'src/index.ts': '/** @internal */\nexport class Secret {}\nexport class Client {}'}
  const api = await replay(t, {...source, 'tsconfig.json': config(true, true)})
  const unstripped = await replay(t, {...source, 'tsconfig.json': config(false, true)})
  const empty = defaults().without(k.EXPORTS).without(k.DECLARATIONS).without(k.MEMBERS)
  const afterWrapped = empty.replace(k.STRIP_INTERNAL, f).after(f.name, select)
  const afterBuiltin = empty.after(k.STRIP_INTERNAL, select)
  for (const pipe of [afterWrapped, afterBuiltin]) {
    assert.deepEqual(
      (await build(api, pipe)).entities.map(e => e.id),
      ['team:Client'],
    )
    assert.deepEqual(
      (await build(unstripped, pipe)).entities.map(e => e.id),
      ['team:Client', 'team:Secret'],
    )
  }
  const slotless = defaults().without(k.STRIP_INTERNAL)
  const single = slotless.after(k.ENTRIES, f)
  const direct = slotless.after(k.ENTRIES, stripStage())
  const expected = ['ts-api:fixture:.:Client', 'ts-api:fixture:.:Client:constructor']
  assert.deepEqual(
    (await build(api, direct)).entities.map(e => e.id),
    expected,
  )
  assert.deepEqual(
    (await build(api, single)).entities.map(e => e.id),
    expected,
  )
})

test('publication lifecycle: entry filters run before publication even without an exports stage', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const dep = "import {Local} from './types.js'; function make(){let c;c=Local;return c}; export class Sub extends make(){}"
  const api = await replay(t, {
    'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': './src/index.ts', './bad': './src/bad.ts'}}),
    'tsconfig.json': config(true, true),
    'src/index.ts': 'export class Client {}',
    'src/bad.ts': dep,
    'src/types.ts': 'interface Ctor {new():{p:number}}; export declare const Local:Ctor',
  })
  const trace: string[] = []
  const filter: ApiStage = {
    name: 'team/filter',
    run({analysis}) {
      trace.push('filter')
      analysis.entries = analysis.entries.filter(entry => entry.subpath === '.')
    },
  }
  const base = defaults()
  const noEx = base.without(k.EXPORTS)
  for (const unfiltered of [base, noEx, noEx.replace(k.DECLARATIONS, manualLifecycleStage('select'))]) {
    await assert.rejects(build(api, unfiltered), /TS4020/u)
  }
  assert.deepEqual((await build(api, noEx.after(k.ENTRIES, filter))).entities, [])
  assert.deepEqual(
    (await build(api, noEx.after(k.ENTRIES, filter).replace(k.DECLARATIONS, manualLifecycleStage('select')))).entities.map(e => e.id),
    ['team:Client'],
  )
  assert.deepEqual(
    (await build(api, base.after(k.ENTRIES, filter).replace(k.DECLARATIONS, manualLifecycleStage('select')))).entities.map(e => e.id),
    ['team:Client'],
  )
  assert.equal((await build(api, base.after(k.ENTRIES, filter).replace(k.EXPORTS, manualLifecycleStage('queue')))).entities.length, 2)
  assert.deepEqual(trace, ['filter', 'filter', 'filter', 'filter'])
})

test('publication lifecycle: manual selectors observe declaration files at source paths under known strip', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const api = await replay(t, {
    'tsconfig.json': config(true, true),
    'src/index.ts': '/** @internal */\nexport class Secret {}\nexport class Client {}',
  })
  for (const mode of ['src', 'dts', 'either'] as const) {
    const seen: boolean[] = []
    const manual: ApiStage = {
      name: 'team/manual',
      run({analysis}) {
        const entry = analysis.entries[0]
        const program = analysis.analysis.project.programs[0]
        assert.ok(entry && program)
        const checker = program.getTypeChecker()
        const candidates = program.getSourceFiles().filter(file => /\/src\/index\.(?:d\.)?ts$/u.test(file.fileName))
        seen.push(...candidates.map(file => file.isDeclarationFile))
        const match = candidates.find(file => {
          if (mode === 'either') return true
          return (mode === 'dts') === file.isDeclarationFile
        })
        if (!match) throw new Error('missing expected file view')
        const mod = checker.getSymbolAtLocation(match)
        assert.ok(mod)
        const symbol = checker.getExportsOfModule(mod).find(item => item.name === 'Client')
        assert.ok(symbol?.valueDeclaration)
        analysis.exports = [
          {
            entry,
            id: 'ts-api:fixture:.:Client',
            name: 'Client',
            checker,
            symbol,
            declaration: symbol.valueDeclaration,
            reported: true,
          },
        ]
      },
    }
    const stripped = defaults().without(k.EXPORTS).after(k.ENTRIES, manual)
    const unstripped = stripped.without(k.STRIP_INTERNAL)
    const wrapped = stripped.replace(k.STRIP_INTERNAL, {name: 'team/f', run: ctx => stripStage().run(ctx)})
    if (mode === 'src') {
      await assert.rejects(build(api, stripped), /Stage "team\/manual" failed/u)
      assert.equal((await build(api, unstripped)).entities.length, 2)
      assert.equal((await build(api, wrapped)).entities.length, 2)
      assert.deepEqual(seen, [true, false, false])
    } else if (mode === 'dts') {
      assert.equal((await build(api, stripped)).entities.length, 2)
      await assert.rejects(build(api, unstripped), /Stage "team\/manual" failed/u)
      await assert.rejects(build(api, wrapped), /Stage "team\/manual" failed/u)
      assert.deepEqual(seen, [true, false, false])
    } else {
      assert.equal((await build(api, stripped)).entities.length, 2)
      assert.equal((await build(api, unstripped)).entities.length, 2)
      assert.equal((await build(api, wrapped)).entities.length, 2)
      assert.deepEqual(seen, [true, false, false])
    }
  }
})

test('publication lifecycle: entry filters reading project facts and post-publish entry mutations recheck scope', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const dep = "import {Local} from './types.js'; function make(){let c;c=Local;return c}; export class Sub extends make(){}"
  const types = 'interface Ctor {new():{p:number}}; export declare const Local:Ctor'
  const brokenMulti = await replay(t, {
    'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': './src/index.ts', './bad': './src/bad.ts'}}),
    'tsconfig.json': config(true, true),
    'src/index.ts': 'export class Client {}',
    'src/bad.ts': dep,
    'src/types.ts': types,
  })
  for (const field of ['errors', 'programs', 'sources'] as const) {
    const filter: ApiStage = {
      name: 'team/filter',
      run({analysis}) {
        assert.ok(Array.isArray(analysis.analysis.project[field]))
        analysis.entries = analysis.entries.filter(entry => entry.subpath === '.')
      },
    }
    const noop: ApiStage = {name: 'team/noop', run: () => undefined}
    assert.equal((await build(brokenMulti, defaults().after(k.ENTRIES, filter))).entities.length, 2, field)
    assert.equal((await build(brokenMulti, defaults().after(k.ENTRIES, filter).after(k.MEMBERS, noop))).entities.length, 2, field)
    assert.deepEqual(
      (
        await build(
          brokenMulti,
          defaults().without(k.EXPORTS).after(k.ENTRIES, filter).replace(k.DECLARATIONS, manualLifecycleStage('select')),
        )
      ).entities.map(e => e.id),
      ['team:Client'],
      field,
    )
  }

  // A non-filtering manual selector after ENTRIES on a broken single-entry package still reports the compiler emit error.
  const brokenSingle = await replay(t, {
    'tsconfig.json': config(true, true),
    'src/index.ts': "export {Sub} from './dep.js'",
    'src/dep.ts': dep,
    'src/types.ts': types,
  })
  const strictDtsSelector: ApiStage = {
    name: 'team/strict-dts',
    run({analysis}) {
      const program = analysis.analysis.project.programs[0]
      const dts = program?.getSourceFiles().find(file => file.fileName.endsWith('/src/index.ts') && file.isDeclarationFile)
      if (!dts) throw new Error('expected declaration view')
    },
  }
  await assert.rejects(build(brokenSingle, defaults().without(k.EXPORTS).after(k.ENTRIES, strictDtsSelector)), /TS4020/u)

  // Adding a secondary entry after an early program read must include it in reader roots and recheck fatal emit errors.
  const validTwo = await replay(t, {
    'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': './src/index.ts', './other': './src/other.ts'}}),
    'tsconfig.json': JSON.stringify({
      compilerOptions: {module: 'NodeNext', target: 'ES2022', strict: true, stripInternal: true, declaration: true, skipLibCheck: true},
      files: ['src/index.ts'],
    }),
    'src/index.ts': "/** @internal */\nexport * from './other.js'\nexport const a=1",
    'src/other.ts': 'export const b=2',
  })
  const badTwo = await replay(t, {
    'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': './src/index.ts', './bad': './src/bad.ts'}}),
    'tsconfig.json': config(true, true),
    'src/index.ts': 'export class Client {}',
    'src/bad.ts': "export {Sub} from './dep.js'",
    'src/dep.ts': dep,
    'src/types.ts': types,
  })
  const expandAfterRead: ApiStage = {
    name: 'team/expand',
    run({analysis}) {
      const saved = [...analysis.entries]
      analysis.entries = saved.filter(entry => entry.subpath === '.')
      // Force initial publication on '.' alone, then restore the second entry.
      assert.ok(analysis.analysis.project.programs[0])
      exportsOf(analysis)
      analysis.entries = saved
    },
  }
  assert.deepEqual(
    (
      await build(validTwo, defaults().without(k.EXPORTS).after(k.ENTRIES, expandAfterRead).before(k.DECLARATIONS, exportsStage()))
    ).entities.map(e => e.id),
    ['ts-api:fixture:.%2Fother:b', 'ts-api:fixture:.:a'],
  )
  await assert.rejects(
    build(badTwo, defaults().without(k.EXPORTS).after(k.ENTRIES, expandAfterRead).replace(k.DECLARATIONS, manualLifecycleStage('select'))),
    /TS4020/u,
  )
})

test('publication lifecycle: an entry hook reading programs preserves the source view for post-draw hooks', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const api = await replay(t, {
    'tsconfig.json': config(true, true),
    'src/index.ts': 'export function f(x = 5) { return x }',
  })
  const probe: ApiStage = {
    name: 'team/probe',
    run({analysis}) {
      assert.equal(
        analysis.analysis.project.programs[0]?.getSourceFiles().some(file => !file.isDeclarationFile),
        true,
      )
    },
  }
  const note: ApiStage = {
    name: 'team/note',
    run({analysis}) {
      for (const item of analysis.declarations()) {
        const decl = item.exported.declaration
        if (ts.isFunctionDeclaration(decl)) {
          const init = decl.parameters[0]?.initializer?.getText()
          if (init !== undefined) item.entity.data = {...item.entity.data, defaultValue: init}
        }
      }
    },
  }
  const result = await build(api, defaults().after(k.ENTRIES, probe).after(k.MEMBERS, note))
  assert.equal(result.entities[0]?.data?.defaultValue, '5')

  // Also verify deferred early strip before entries strips internal private brands and enum members identically.
  const factsApi = await replay(t, {
    'tsconfig.json': config(true, true),
    'src/index.ts':
      'export class Branded {\n/** @internal */\nprivate brand = 1\nshown = 1\n}\nexport enum Level { Low = 0,\n/** @internal */\nSecret = 1, High = 2 }',
  })
  const earlyWrapped = defaults()
    .without(k.STRIP_INTERNAL)
    .before(k.ENTRIES, {name: 'team/early', run: ctx => stripStage().run(ctx)})
  assert.deepEqual(await build(factsApi, earlyWrapped), await build(factsApi, defaults()))
})

test('publication lifecycle: swallowed strip errors and fallback-view draws fail closed with causal diagnostics', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const dep = "import {Local} from './types.js'; function make(){let c;c=Local;return c}; export class Sub extends make(){}"
  const types = 'interface Ctor {new():{p:number}}; export declare const Local:Ctor'
  const rootBad = await replay(t, {
    'tsconfig.json': config(true, true),
    'src/index.ts': dep,
    'src/types.ts': types,
  })
  const swallowStrip: ApiStage = {
    name: 'team/swallow',
    async run(ctx) {
      try {
        await stripStage().run(ctx)
      } catch {
        // An opaque wrapper that swallows a strip failure must not bypass declaration-emit validation.
      }
    },
  }
  await assert.rejects(build(rootBad, defaults().replace(k.STRIP_INTERNAL, swallowStrip)), /TS4020/u)

  const brokenMulti = await replay(t, {
    'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': './src/index.ts', './bad': './src/bad.ts'}}),
    'tsconfig.json': config(true, true),
    'src/index.ts': '/** @internal */\nexport class Secret {}\nexport class Client {}',
    'src/bad.ts': dep,
    'src/types.ts': types,
  })
  const leakyCombinedHook: ApiStage = {
    name: 'team/leaky-hook',
    run({analysis, graph}) {
      const program = analysis.analysis.project.programs[0]
      assert.ok(program)
      const checker = program.getTypeChecker()
      const file = program.getSourceFiles().find(candidate => candidate.fileName.endsWith('/src/index.ts'))
      assert.ok(file)
      const mod = checker.getSymbolAtLocation(file)
      assert.ok(mod)
      for (const symbol of checker.getExportsOfModule(mod)) {
        graph.draw({id: `team:${symbol.name}`, kind: 'doc', label: symbol.name})
      }
      analysis.entries = analysis.entries.filter(entry => entry.subpath === '.')
    },
  }
  await assert.rejects(build(brokenMulti, defaults().without(k.EXPORTS).after(k.ENTRIES, leakyCombinedHook)), /TS4020/u)

  const quota = new Error('quota')
  const throwingReader: ApiStage = {
    name: 'team/throwing-reader',
    run({analysis}) {
      assert.ok(analysis.analysis.project.programs[0])
      throw quota
    },
  }
  await assert.rejects(build(brokenMulti, defaults().without(k.EXPORTS).after(k.ENTRIES, throwingReader)), (error: unknown) => {
    assert.ok(error instanceof Error)
    assert.match(error.message, /TS4020/u)
    assert.equal(error.cause, quota)
    return true
  })
})

test('publication lifecycle: fallback guards survive same-stage republish and swallowed strip halts trailing stages', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const dep = "import {Local} from './types.js'; function make(){let c;c=Local;return c}; export class Sub extends make(){}"
  const types = 'interface Ctor {new():{p:number}}; export declare const Local:Ctor'
  const brokenMulti = await replay(t, {
    'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': './src/index.ts', './bad': './src/bad.ts'}}),
    'tsconfig.json': config(true, true),
    'src/index.ts': '/** @internal */\nexport class Secret {}\nexport class Client {}',
    'src/bad.ts': dep,
    'src/types.ts': types,
  })

  // F1 variant 1: drawing to graph during fallback then filtering entries and republishing in the same stage must still fail closed.
  const drawThenRepublish: ApiStage = {
    name: 'team/draw-then-republish',
    run({analysis, graph}) {
      const program = analysis.analysis.project.programs[0]
      assert.ok(program)
      const checker = program.getTypeChecker()
      const file = program.getSourceFiles().find(candidate => candidate.fileName.endsWith('/src/index.ts'))
      assert.ok(file)
      const mod = checker.getSymbolAtLocation(file)
      assert.ok(mod)
      for (const symbol of checker.getExportsOfModule(mod)) {
        graph.draw({id: `team:${symbol.name}`, kind: 'doc', label: symbol.name})
      }
      analysis.entries = analysis.entries.filter(entry => entry.subpath === '.')
      analysis.exports = exportsOf(analysis)
    },
  }
  await assert.rejects(build(brokenMulti, defaults().without(k.EXPORTS).after(k.ENTRIES, drawThenRepublish)), /TS4020/u)

  // F1 variant 2: committing metadata or context starting-point entries during fallback must also fail closed.
  const metadataLeak: ApiStage = {
    name: 'team/metadata-leak',
    run(ctx) {
      assert.ok(ctx.analysis.analysis.project.programs[0])
      ctx.metadata.leaked = ['Secret']
      ctx.analysis.entries = ctx.analysis.entries.filter(entry => entry.subpath === '.')
    },
  }
  await assert.rejects(build(brokenMulti, defaults().without(k.EXPORTS).after(k.ENTRIES, metadataLeak)), /TS4020/u)

  const entryLeak: ApiStage = {
    name: 'team/entry-leak',
    run(ctx) {
      assert.ok(ctx.analysis.analysis.project.programs[0])
      ctx.addEntry('team', 'Secret', 'Secret', {}, [])
      ctx.analysis.entries = ctx.analysis.entries.filter(entry => entry.subpath === '.')
    },
  }
  await assert.rejects(build(brokenMulti, defaults().without(k.EXPORTS).after(k.ENTRIES, entryLeak)), /TS4020/u)

  // F2: a swallowed strip failure must stop before any trailing stage runs on the unstripped source view.
  const rootBad = await replay(t, {
    'tsconfig.json': config(true, true),
    'src/index.ts': dep,
    'src/types.ts': types,
  })
  let trailingRan = false
  const swallowStrip: ApiStage = {
    name: 'team/swallow',
    async run(ctx) {
      try {
        await stripStage().run(ctx)
      } catch {
        // Swallowed intentionally to test stage-boundary enforcement.
      }
    },
  }
  const trailingCheck: ApiStage = {
    name: 'team/check',
    run() {
      trailingRan = true
      throw new Error('trailing stage should not run')
    },
  }
  await assert.rejects(build(rootBad, defaults().replace(k.STRIP_INTERNAL, swallowStrip).after('team/swallow', trailingCheck)), /TS4020/u)
  assert.equal(trailingRan, false)

  // F4: a combined entry-filter + exportsOf replacement in the EXPORTS slot succeeds when no fallback output was committed.
  const combinedExports: ApiStage = {
    name: 'team/combined-exports',
    run({analysis}) {
      assert.ok(analysis.analysis.project.sources.length > 0)
      analysis.entries = analysis.entries.filter(entry => entry.subpath === '.')
      analysis.exports = exportsOf(analysis)
    },
  }
  assert.deepEqual(
    (await build(brokenMulti, defaults().replace(k.EXPORTS, combinedExports))).entities.map(entity => entity.id),
    ['ts-api:fixture:.:Client', 'ts-api:fixture:.:Client:constructor'],
  )
})

test('publication lifecycle: pre-export manual draws and surfaces maps shared across strip use published declarations', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  const strippedPkg = await replay(t, {
    'tsconfig.json': config(true, true),
    'src/index.ts': '/** @internal */\nexport class Secret {}\nexport class Client {}',
  })
  const manualDraw: ApiStage = {
    name: 'team/manual-draw',
    run({analysis}) {
      const entry = analysis.entries[0]
      const program = analysis.analysis.project.programs[0]
      assert.ok(entry && program)
      const checker = program.getTypeChecker()
      const file = program.getSourceFiles().find(candidate => candidate.fileName.endsWith('/src/index.ts'))
      assert.ok(file)
      const mod = checker.getSymbolAtLocation(file)
      assert.ok(mod)
      const surfaces = new Map<string, string>()
      for (const symbol of checker.getExportsOfModule(mod)) {
        const declaration = symbol.valueDeclaration ?? symbol.declarations?.[0]
        assert.ok(declaration)
        declare(
          analysis,
          {
            entry,
            id: `ts-api:fixture:.:${symbol.name}`,
            name: symbol.name,
            checker,
            symbol,
            declaration,
            reported: true,
          },
          surfaces,
        )
      }
    },
  }
  assert.deepEqual(
    (await build(strippedPkg, defaults().after(k.ENTRIES, manualDraw))).entities.map(entity => [entity.id, entity.data?.signature]),
    [
      ['ts-api:fixture:.:Client', 'class Client'],
      ['ts-api:fixture:.:Client:constructor', 'new (): Client'],
    ],
  )

  // Sharing a surfaces map across stripInternal().run(ctx) must compare published surfaces, catching real conflicts and allowing matching ones.
  const dualBase = {
    'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': {import: './src/index.ts', require: './src/b.ts'}}}),
    'tsconfig.json': config(true, true),
    'src/index.ts': 'export interface Foo {\n/** @internal */\nx: number\n}',
  }
  const sharedAcrossStrip: ApiStage = {
    name: 'team/shared-across-strip',
    async run(ctx) {
      const surfaces = new Map<string, string>()
      const imp = ctx.analysis.exports.find(item => item.entry.file.endsWith('/src/index.ts'))
      assert.ok(imp)
      declare(ctx.analysis, imp, surfaces)
      await stripStage().run(ctx)
      const req = ctx.analysis.exports.find(item => item.entry.file.endsWith('/src/b.ts'))
      assert.ok(req)
      declare(ctx.analysis, req, surfaces)
    },
  }
  const acrossStripPipe = defaults().without(k.DECLARATIONS).without(k.MEMBERS).replace(k.STRIP_INTERNAL, sharedAcrossStrip)
  const divergent = await replay(t, {...dualBase, 'src/b.ts': 'export interface Foo {\nx: number\n}'})
  await assert.rejects(build(divergent, acrossStripPipe), (error: unknown) => {
    assert.ok(error instanceof Error)
    const conflict = error.name === 'StageFailure' && error.cause instanceof Error ? error.cause : error
    assert.match(conflict.message, /Conflicting public exports/u)
    return true
  })
  const matching = await replay(t, {...dualBase, 'src/b.ts': 'export interface Foo {}'})
  assert.deepEqual(
    (await build(matching, acrossStripPipe)).entities.map(entity => [entity.id, entity.data?.signature]),
    [['ts-api:fixture:.:Foo', 'interface Foo']],
  )
})

test('publication lifecycle: a fully stripped draw leaves no stale condition surface', async t => {
  const k = TYPESCRIPT_PUBLIC_API
  for (const hidden of [false, true]) {
    const pkg = await replay(t, {
      'package.json': JSON.stringify({name: 'fixture', type: 'module', exports: {'.': {import: './src/index.ts', require: './src/b.ts'}}}),
      'tsconfig.json': config(true, true),
      'src/index.ts': `${hidden ? '/** @internal */\n' : ''}export interface Foo {x: number}\nexport {}`,
      'src/b.ts': 'export interface Foo {}',
    })
    const stage: ApiStage = {
      name: 'team/all-stripped',
      async run(ctx) {
        const surfaces = new Map<string, string>()
        const imp = ctx.analysis.exports.find(item => item.entry.file.endsWith('/src/index.ts'))
        assert.ok(imp)
        declare(ctx.analysis, imp, surfaces)
        assert.equal(surfaces.size, 1)
        await stripStage().run(ctx)
        const req = ctx.analysis.exports.find(item => item.entry.file.endsWith('/src/b.ts'))
        assert.ok(req)
        assert.equal(surfaces.size, hidden ? 0 : 1)
        declare(ctx.analysis, req, surfaces)
      },
    }
    const pipe = defaults().without(k.DECLARATIONS).without(k.MEMBERS).replace(k.STRIP_INTERNAL, stage)
    if (hidden) {
      assert.deepEqual(
        (await build(pkg, pipe)).entities.map(e => e.id),
        ['ts-api:fixture:.:Foo'],
      )
    } else {
      await assert.rejects(build(pkg, pipe), (error: unknown) => {
        assert.ok(error instanceof Error)
        const conflict = error.name === 'StageFailure' && error.cause instanceof Error ? error.cause : error
        assert.match(conflict.message, /Conflicting public exports/u)
        return true
      })
    }
  }
})
