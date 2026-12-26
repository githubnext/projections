import assert from 'node:assert/strict'
import test from 'node:test'
import {verdict} from './typescript-public-api/oracle.ts'
import {extract, PACKAGE, surface} from './typescript-public-api/package.ts'

const source = `export class Acc {
  get x():string { return "" }
  /** @internal */
  set x(v:string) {}
}
export interface Base {
  /** @internal */
  (x: string): number
  /** @internal */
  new (x:string): Base
  /** @internal */
  [k:string]: unknown
}
export interface Child extends Base {}
type Key=string
export interface Aliased {
  /** @internal */
  [k:Key]: unknown
}
export class Parent {
  /** @internal */
  constructor(x:string){}
}
export class Derived extends Parent {}
export interface Obj { a:string }
/** @internal */
export const Obj={ secret:1 }
export type Tag = { x:string }
/** @internal */
export const Tag=12
export interface Fn { a:number }
/** @internal */
export function Fn(x:number) {}
export enum E {
  A,
  /** @internal */
  Hidden=4
}
export namespace E { export const shown=1 }
export namespace Outer.Inner {
  export interface Visible { x:string }
  /** @internal */
  export interface Hidden { x:number }
}
export namespace Values.Inner {
  export const shown=1
  /** @internal */
  export const secret=2
}
export interface Factory { name: string }
/** @internal */
export const Factory = class { constructor(value:string){} }
export enum Split { First = 1 }
export enum Split {
  Second = 2,
  /** @internal */
  Secret = 3
}
`

test('stripInternal follows emitted declarations across merged and inherited surfaces', async t => {
  const actual = await surface(t, source)
  const visible = await surface(t, source.replaceAll(/ *\/\*\* @internal \*\/\n[^\n]*\n/gu, ''))
  const publicSurface = await surface(t, source, {}, false)
  for (const [id, expected] of visible) {
    await t.test(id, () => {
      assert.deepEqual(actual.get(id), expected)
    })
  }
  for (const id of [
    'Base:call',
    'Base:construct',
    'Base:index:string',
    'Child:call',
    'Child:construct',
    'Child:index:string',
    'Aliased:index:string',
    'Obj:static:secret',
    'Tag:value',
    'Fn:static-call',
    'Factory:constructor',
  ]) {
    await t.test(`hidden ${id}`, () => {
      assert.ok(publicSurface.has(id))
      assert.ok(!actual.has(id))
    })
  }
  assert.notDeepEqual(publicSurface.get('Acc:instance:x'), actual.get('Acc:instance:x'))
})

test('only a surviving route through star barrels exposes a name', async t => {
  const files = {
    'src/leaf.ts': 'export const visible = 1; export {visible as renamed}',
    'src/barrel.ts': `export * from './index.js'
/** @internal */
export * from './leaf.js'`,
  }
  const entry = "export * from './barrel.js'; export const own = 2"
  const hidden = await surface(t, entry, files)
  assert.deepEqual([...hidden.keys()], ['own'])
  const both = await surface(t, `${entry}; export * from './leaf.js'`, files)
  // The back edge cannot supply the leaf. Only the direct hop survives stripping.
  assert.deepEqual(both, await surface(t, "export * from './leaf.js'; export const own = 2", files))
  const indirect = await surface(t, entry, files, false)
  assert.deepEqual(indirect, await surface(t, entry, {...files, 'src/barrel.ts': "export * from './leaf.js'"}))
  assert.notDeepEqual(both, indirect)
  assert.ok(both.has('visible') && both.has('renamed'))
})

test('an internal default assignment leaves the named binding public', async t => {
  const entry = `export const local = 1
/** @internal */
export default local`
  assert.deepEqual([...(await surface(t, entry)).keys()], ['local'])
  assert.ok((await surface(t, entry, {}, false)).has('default'))
})

test('mixed origins retain a public signature, writable property and companion', async t => {
  const mixed = await surface(
    t,
    `export interface Base {
  /** @internal */
  (x:number): number
  [key:number]: unknown
}
export interface Child extends Base { (x:string): string }
export class Writable {
  get x() {return 1}
  set x(value:number) {}
}
export interface Item { x: number }
export const Item = { build: 1 }`,
  )
  assert.equal(mixed.get('Child:call')?.data?.signature, '(x: string): string')
  assert.ok(mixed.has('Child:index:number'))
  assert.ok(mixed.has('Item:static:build'))
  assert.equal(mixed.get('Writable:instance:x')?.data?.signature, 'x: number')
})

test('constructor removal exposes the implicit signature, not an absent member', async t => {
  const build = (ctor: string) =>
    extract(
      t,
      {
        'src/index.ts': `export class Parent {
${ctor}
}
export class Derived extends Parent {}`,
        'tsconfig.json': JSON.stringify({
          compilerOptions: {strict: true, module: 'nodenext', target: 'es2022', stripInternal: true, skipLibCheck: true},
        }),
      },
      {printed: false},
    )
  const hidden = await build('/** @internal */\nconstructor(x:string){}')
  const visible = await build('constructor(x:string){}')
  for (const control of ['', 'constructor(){}']) {
    const other = await build(control)
    assert.equal((await verdict(hidden, other)).changed, 0)
    assert.equal((await verdict(other, hidden)).changed, 0)
  }
  for (const result of [await verdict(hidden, visible), await verdict(visible, hidden)]) {
    for (const name of ['Parent', 'Derived']) {
      assert.equal(result.levels[`ts-api:${encodeURIComponent(PACKAGE)}:.:${name}:constructor`], 'breaking')
    }
  }
})

test('a hidden override falls back to the instantiated public base, including through another subclass', async t => {
  const program = `export class Root<T> { constructor(value:T){} }
 export class Mid extends Root<number> {
 /** @internal */
 constructor(x:string){super(1)}
 }
 export class Leaf extends Mid {}
 export interface Dict { [k:string]:unknown }
 export interface Specific extends Dict {
 /** @internal */
 [k:string]:string
 }
 export interface Make { new (n:number):Dict }
 export interface Both extends Make {
 /** @internal */
 new (s:string):Specific
 }`
  const actual = await surface(t, program)
  const expected = await surface(t, program.replaceAll(/ *\/\*\* @internal \*\/\n[^\n]*\n/gu, ''))
  for (const id of ['Mid:constructor', 'Leaf:constructor', 'Specific:index:string', 'Both:construct']) {
    assert.ok(expected.has(id))
    assert.deepEqual(actual.get(id), expected.get(id))
  }
})

test('duplicate string indexes are invalid input, unlike an inherited override', async t => {
  await assert.rejects(
    surface(
      t,
      `export interface Dict {
 /** @internal */
 [k:string]:unknown }
 export interface Dict { [k:string]:unknown }`,
    ),
    /TS2374|Duplicate index signature/u,
  )
})

test('stripping a companion keeps just the public type, including its type namespace', async t => {
  const program = `export interface Widget { a:string }
 export namespace Widget { export type Part=number }
 /** @internal */
 export const Widget=12
 export interface C { a:string }
 /** @internal */
 export class C { b=1 }
 class Secret { inherited=2 }
 /** @internal */
 export class Foo extends Secret { b=1 }
 export interface Foo { a:string }`
  const plain = program.replaceAll(/ *\/\*\* @internal \*\/\n[^\n]*\n/gu, '')
  assert.deepEqual(await surface(t, program), await surface(t, plain))
})

test('a nested public property named like a stripped enum member keeps its name and closing brace', async t => {
  const sourceText = `export enum E { A=0,
 /** @internal */
 z=1
 }
 export namespace E { export const meta={a:1,z:2} }`
  for (const name of ['z', 'b']) {
    const program = sourceText.replace('z:2', `${name}:2`)
    assert.deepEqual(await surface(t, program), await surface(t, program.replace('z=1', '')))
  }
})

test('a stripped named re-export cannot mask a public star or rescue a stripped star', async t => {
  const files = {
    'src/leaf.ts': 'export const x=1',
    'src/internal.ts': "/** @internal */\nexport { x } from './leaf.js'",
    'src/public.ts': "export * from './leaf.js'",
    'src/deep.ts': "/** @internal */\nexport * from './leaf.js'",
    'src/hop.ts': "export * from './deep.js'",
  }
  const check = async (route: string) => (await surface(t, `export const own=1; ${route}`, files)).has('x')
  assert.ok(await check("export * from './internal.js'; export * from './public.js'"))
  assert.ok(await check("export * from './public.js'; export * from './internal.js'"))
  assert.ok(!(await check("export * from './hop.js'; export * from './internal.js'")))
  assert.ok(await check("export {x} from './leaf.js'; export * from './internal.js'"))
})

test('a stripped constructor in a separate module inherits the public base parameter', async t => {
  const entry = "export { Parent } from './parent.js'; import { Parent } from './parent.js'; export class Derived extends Parent {}"
  const hidden = `class Root { constructor(value:number){} }
 export class Parent extends Root {
 /** @internal */
 constructor(s:string){ super(1) }
 }`
  const active = await surface(t, entry, {'src/parent.ts': hidden})
  const control = await surface(t, entry, {'src/parent.ts': hidden.replace('constructor(s:string){ super(1) }', '')})
  for (const name of ['Parent', 'Derived']) {
    const id = `${name}:constructor`
    assert.ok(control.has(id))
    assert.deepEqual(active.get(id), control.get(id))
  }
})
