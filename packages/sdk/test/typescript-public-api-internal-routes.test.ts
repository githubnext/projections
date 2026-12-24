import assert from 'node:assert/strict'
import test from 'node:test'
import {surface} from './typescript-public-api/package.ts'

test('a removed named export stops shadowing the public star in its own barrel', async t => {
  const files = {'src/leaf.ts': 'export const x=1', 'src/other.ts': 'export const x=2'}
  const star = "export * from './leaf.js'"
  const entry = "export * from './mid.js'"
  for (const leaf of ['leaf', 'other']) {
    const mid = `/** @internal */
 export {x} from './${leaf}.js'
 ${star}`
    assert.deepEqual(await surface(t, mid, files), await surface(t, star, files))
    assert.deepEqual(await surface(t, entry, {...files, 'src/mid.ts': mid}), await surface(t, entry, {...files, 'src/mid.ts': star}))
  }
})

test('namespace-only companions and hidden namespaces keep the surviving declaration form', async t => {
  const src = `export namespace W { export type P = number }
 /** @internal */
 export const W=1
 export namespace N { export type P = number }
 /** @internal */
 export class N { hidden=1 }
 /** @internal */
 export interface O { id:number }
 export const O={ok:true}
 export enum E { A=0,z=1 }
 /** @internal */
 export namespace E { export const meta={a:1,z:2} }`
  const control = src.replaceAll(/ *\/\*\* @internal \*\/\n[^\n]*/gu, '')
  const actual = await surface(t, src)
  assert.deepEqual(actual, await surface(t, control))
  assert.notDeepEqual(actual, await surface(t, src, {}, false))
})

test('a stripped private constructor leaves an implicit constructor, an unmarked private constructor stays private', async t => {
  const src = `export class Box {
 /** @internal */
 private constructor(x:string){}
 static make():Box { return new Box("") }
 }
 export class Locked { private constructor(){} }`
  const actual = await surface(t, src)
  const control = await surface(
    t,
    src.replace('/** @internal */\n private constructor(x:string){}', '').replace('new Box("")', 'new Box()'),
  )
  assert.ok(actual.has('Box:constructor'))
  assert.ok(!actual.has('Locked:constructor'))
  assert.deepEqual(actual, control)
})

test('a changed inherited overload is removed from both the expanded base and the member', async t => {
  const src = `interface Base {
 /** @internal */
 (x:number):number
 (x:string):string
 }
 export interface Child extends Base {}`
  const actual = await surface(t, src)
  assert.deepEqual(actual, await surface(t, src.replace('/** @internal */\n (x:number):number', '')))
  assert.notDeepEqual(actual, await surface(t, src, {}, false))
})

test('the surviving star determines whether a class still has a runtime binding', async t => {
  const files = {'src/c.ts': 'export class C { static s=1 }'}
  for (const [removed, remaining] of [
    ["export type {C} from './c.js'", "export * from './c.js'"],
    ["export {C} from './c.js'", "export type * from './c.js'"],
    ['export class C {}', "export * from './c.js'"],
    ["export type {C} from './c.js'", "export type * from './c.js'\nexport * from './c.js'"],
  ] as const) {
    const actual = await surface(t, `/** @internal */\n${removed}\n${remaining}`, files)
    const control = await surface(t, remaining, files)
    assert.equal(actual.has('C:constructor'), remaining.includes('export *'))
    assert.deepEqual(actual, control)
  }
})

test('a stripped local declaration cannot consume a printed star hop', async t => {
  const star = "export * from './leaf.js'"
  const files = {'src/leaf.ts': 'export const x=1'}
  assert.deepEqual(await surface(t, `/** @internal */\nexport const x=1\n${star}`, files), await surface(t, star, files))
})
