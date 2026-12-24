import assert from 'node:assert/strict'
import test from 'node:test'
import type {ApiStage} from '@githubnext/projections-sdk/extractors/typescript-public-api'
import {extract, surface} from './typescript-public-api/package.ts'

const mark = '/** @internal */\n'
const config = JSON.stringify({
  compilerOptions: {module: 'nodenext', target: 'es2022', strict: true, stripInternal: true, skipLibCheck: true},
  include: ['src'],
})

test('a public named hop follows the surviving symbol in a nested barrel, even under another name', async t => {
  const files = {'src/leaf.ts': 'export const x=1', 'src/other.ts': 'export const x=2'}
  const star = "export * from './leaf.js'"
  const entry = "export {x as value} from './mid.js'; export const kept=1"
  const control = await surface(t, entry, {...files, 'src/mid.ts': star})
  assert.ok(control.has('value'))
  for (const name of ['leaf', 'other']) {
    const mid = `${mark}export {x} from './${name}.js'\n${star}`
    assert.deepEqual(await surface(t, entry, {...files, 'src/mid.ts': mid}), control)
  }
})

test('a dead star cannot print a value hop over a surviving type-only route', async t => {
  const entry = "export * from './dead.js'\nexport type * from './leaf.js'"
  const files = {'src/leaf.ts': 'export class Box {}', 'src/dead.ts': 'export {}'}
  const live = await surface(t, entry, files)
  assert.equal(live.has('Box:constructor'), false)
  assert.deepEqual(await surface(t, entry, {...files, 'src/dead.ts': `${mark}export { Box } from './leaf.js'`}), live)
})

test('only surviving private members pin a re-export to a nominal file', async t => {
  const entry = "export {Box} from './box.js'"
  const read = (ctor: string, body: string) =>
    surface(t, entry, {'src/box.ts': `export class Box {\n${ctor}\nstatic make():Box { return new Box(${body}) } }`})
  const control = await read('', '')
  assert.deepEqual(await read(`${mark}private constructor(x:string){}`, '""'), control)
  assert.notDeepEqual(await read('private constructor(x:string){}', '""'), control)
})

test('expanded inherited named members follow the unexported base across files', async t => {
  const entry = "import type {Base} from './base.js'; export interface Sub extends Base {}"
  const files = {'src/base.ts': `export interface Base {\n${mark}hidden:string;shown:number}`}
  assert.deepEqual(await surface(t, entry, files), await surface(t, entry, {'src/base.ts': 'export interface Base {shown:number}'}))
  assert.notDeepEqual(await surface(t, entry, files), await surface(t, entry, files, false))
})

test('native extension facts survive rebinding without restoring a removed member', async t => {
  const stage: ApiStage = {
    name: 'test/annotate',
    run({analysis}) {
      for (const {entity} of analysis.members()) {
        if (entity.label !== 'constructor') continue
        if (entity.id.includes(':Removed:')) analysis.remove(entity.id)
        else {
          const contract = entity.data?.contract
          assert.ok(contract !== null && typeof contract === 'object' && !Array.isArray(contract))
          entity.data = {...entity.data, sample: 1, contract: {...contract, native: {example: 1}}}
        }
      }
    },
  }
  const src = ['Kept', 'Removed'].map(name => `export class ${name} {\n${mark}constructor(x:string){} }`).join('\n')
  const out = await extract(t, {'tsconfig.json': config, 'src/index.ts': src}, {stage})
  const ctors = out.entities.filter(e => e.label === 'constructor')
  assert.equal(ctors.length, 1)
  assert.equal(ctors[0]?.data?.signature, 'new (): Kept')
  assert.equal(ctors[0].data.sample, 1)
  assert.match(JSON.stringify(ctors[0].data.contract), /"example":1/u)
})

test('a merged class keeps its value location after its constructor is stripped', async t => {
  const src = `export interface S { a:string }\nexport class S {\n${mark}constructor(x:string){} }`
  const out = await extract(t, {'tsconfig.json': config, 'src/index.ts': src})
  assert.equal(out.entities.find(e => e.label === 'S')?.evidence?.[0]?.location?.line, 2)
})

test('static index comments need their own line; inline comments leave a printed index', async t => {
  const control = await surface(t, 'export class Dict {}')
  const read = (space: string) => surface(t, `export class Dict {${space}/** @internal */ static [key:string]: unknown }`)
  assert.deepEqual(await read('\n'), control)
  assert.notDeepEqual(await read(' '), control)
})

test('a hidden interface leaves a callable value and its property intact', async t => {
  const fn = 'export const Fn: { (): void; ok: boolean } = Object.assign(() => {}, { ok: true })'
  const control = await surface(t, fn)
  assert.ok(control.has('Fn:static:ok'))
  assert.deepEqual(await surface(t, `${mark}export interface Fn { id:number }\n${fn}`), control)
})

test('a hidden namespace before an enum does not add declare to its signature', async t => {
  const src = 'export enum E { A=0 }'
  assert.deepEqual(await surface(t, `${mark}export namespace E {export type Meta=number}\n${src}`), await surface(t, src))
})

test('a named hop cannot revive an export reached only through a stripped star', async t => {
  const entry = "export {x as value} from './mid.js'; export const kept=1"
  const files = {'src/leaf.ts': 'export const x=1', 'src/mid.ts': "export * from './leaf.js'"}
  const hidden = {...files, 'src/mid.ts': `${mark}${files['src/mid.ts']}`}
  assert.ok((await surface(t, entry, files)).has('value'))
  assert.ok((await surface(t, entry, hidden, false)).has('value'))
  assert.ok(!(await surface(t, entry, hidden)).has('value'))
})
test('a stripped constructor can leave a nominal parameter property behind', async t => {
  const entry = "export {Box} from './box.js'"
  const read = async (param: string, comment = mark) => {
    const api = await surface(t, entry, {'src/box.ts': `export class Box {\n${comment}constructor(${param}){} }`})
    return JSON.stringify(api.get('Box')?.data)
  }
  assert.match(await read('private x:string', ''), /src\/box\.ts/u)
  assert.match(await read('private x:string'), /src\/box\.ts/u)
  assert.match(await read('protected x:string'), /src\/box\.ts/u)
  assert.match(await read('public x:string'), /<module>/u)
  assert.match(await read('/** @internal */ private x:string'), /<module>/u)
})

test('a cyclic star cannot turn a type-only path into a value path', async t => {
  const entry = "export * from './m.js'\nexport type * from './b.js'"
  const files = {'src/b.ts': 'export class C { static s=1 }', 'src/a.ts': "export * from './index.js'"}
  const read = (prefix: string) => surface(t, entry, {...files, 'src/m.ts': `${prefix}export type * from './b.js'`})
  const control = await read('')
  assert.ok(control.has('C') && !control.has('C:static:s'))
  assert.deepEqual(await read("export * from './a.js'\n"), control)
})

test('a stripped override exposes the inherited property', async t => {
  const read = (body: string) => surface(t, `interface Base { prop:string|number } export interface Sub extends Base {\n${body}}`)
  const control = await read('')
  assert.ok(control.has('Sub:instance:prop'))
  assert.deepEqual(await read(`${mark}prop:string`), control)
  assert.notDeepEqual(await read('prop:string'), control)
})

test('a public override does not keep an internal property in the expanded base', async t => {
  const read = (body: string) => surface(t, `interface Base {\n${body}shown:string } export interface Sub extends Base { hidden:number }`)
  const control = await read('')
  assert.ok(control.has('Sub:instance:hidden'))
  assert.deepEqual(await read(`${mark}hidden:number;`), control)
  assert.notDeepEqual(await read('hidden:number;'), control)
})

test('a private identifier leaves a nominal placeholder even when marked', async t => {
  const read = (body: string) => surface(t, "export {C} from './c.js'", {'src/c.ts': `export class C {\n${body}}`})
  const control = await read('#x=1')
  assert.notDeepEqual(control, await read(''))
  assert.deepEqual(await read(`${mark}#x=1`), control)
})

test('a constructor implementation alone cannot pin the route', async t => {
  const read = (body: string) => surface(t, "export {C} from './c.js'", {'src/c.ts': `export class C {\n${body}}`})
  const ctor = 'private constructor(x:string); private constructor(x?:string) {}'
  const control = await read('')
  assert.notDeepEqual(await read(ctor), control)
  assert.deepEqual(await read(mark + ctor), control)
})

test('an unemitted overload body does not hide a star hop', async t => {
  const read = (body: string) =>
    surface(t, `${body}export * from './leaf.js'`, {'src/leaf.ts': 'export function fn(x:string):string{return x}'})
  assert.deepEqual(
    await read(`${mark}export function fn(x:number):number;\nexport function fn(x:number):number{return x}\n`),
    await read(''),
  )
})

test('a merged interface owns the evidence when all function overloads disappear', async t => {
  const src = `${mark}export function Foo():void;\nexport function Foo():void {}\nexport interface Foo { a:string }`
  const out = await extract(t, {'tsconfig.json': config, 'src/index.ts': src})
  assert.equal(out.entities.find(e => e.label === 'Foo')?.evidence?.[0]?.location?.line, 4)
})

test('dependents name the public symbol revealed by a stripped shadow', async t => {
  const read = (body: string) =>
    surface(
      t,
      `import type {Foo as RealFoo} from './real.js'\n${body}export * from './real.js'\nexport declare function useFoo(f:RealFoo):void`,
      {'src/real.ts': 'export interface Foo { x:number }'},
    )
  const control = await read('')
  assert.equal(control.get('useFoo')?.data?.signature, 'useFoo(f: Foo): void')
  assert.deepEqual(await read(`${mark}export interface Foo { y:string }\n`), control)
})
