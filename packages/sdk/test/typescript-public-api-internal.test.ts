import assert from 'node:assert/strict'
import test, {type TestContext} from 'node:test'
import type {Extraction} from '@githubnext/projections-sdk/extractors/typescript-public-api'
import {extract, PACKAGE} from './typescript-public-api/package.ts'

const compilerOptions = {strict: true, module: 'nodenext', moduleResolution: 'nodenext', target: 'es2022', noEmit: true, skipLibCheck: true}

/** A tsconfig with the fixture's options, `stripInternal` set as given. */
function tsconfig(stripInternal: boolean): string {
  return JSON.stringify({compilerOptions: {...compilerOptions, stripInternal}, include: ['src']})
}

/** Each entity's ID after the package and subpath. */
function ids(extraction: Extraction): Set<string> {
  const prefix = `ts-api:${encodeURIComponent(PACKAGE)}:.:`
  return new Set(extraction.entities.map(entity => entity.id.slice(prefix.length)))
}

/** Each entity's `contract.printed`, by its ID after the package and subpath. */
function printedTexts(extraction: Extraction): Map<string, unknown> {
  const prefix = `ts-api:${encodeURIComponent(PACKAGE)}:.:`
  return new Map(
    extraction.entities.map(entity => {
      const contract = entity.data?.contract
      const facts = typeof contract === 'object' && contract !== null && !Array.isArray(contract) ? contract : {}
      return [entity.id.slice(prefix.length), facts.printed]
    }),
  )
}

const options = `export interface ResolveOptions {
  root: string
  /** @internal */
  externalize?: boolean
  // @internal
  idOnly?: boolean
}
`

const api = `${options}
/** @internal */
export function resolveInternal(): void {}

/** @internal */
export const hidden = 1, alsoHidden = 2

export class Plugin {
  constructor(
    /** @internal */
    public readonly id: string,
    public readonly name: string,
  ) {}
  /** @internal */
  cache = new Map<string, string>()
  /** @internal */
  load(id: string): void
  /** @internal */
  load(id: string, force: boolean): void
  load(id: string, force?: boolean): void {}
  /** @internal */
  run(): void
  run(force: boolean): void
  run(force?: boolean): void {}
}

/** @internal */
export interface Merged { hidden: string }
export interface Merged { shown: string }

export type Literal = {
  /** @internal */
  kept: string
}

export type { Declared } from './declared.js'
`

const declared = `export interface Declared {
  /** @internal */
  kept: string
}
`

const internalIds = [
  'ResolveOptions:instance:externalize',
  'ResolveOptions:instance:idOnly',
  'resolveInternal',
  'hidden',
  'alsoHidden',
  'Plugin:instance:id',
  'Plugin:instance:cache',
  'Plugin:instance:load',
  'Merged:instance:hidden',
]

const publishedIds = [
  'ResolveOptions',
  'ResolveOptions:instance:root',
  'Plugin',
  'Plugin:instance:name',
  'Plugin:instance:run',
  'Merged',
  'Merged:instance:shown',
  'Literal',
  'Declared',
  'Declared:instance:kept',
]

/** The package's API extracted under a tsconfig with `stripInternal` as given. */
async function extracted(t: TestContext, stripInternal: boolean): Promise<Set<string>> {
  const files = {'tsconfig.json': tsconfig(stripInternal), 'src/index.ts': api, 'src/declared.d.ts': declared}
  return ids(await extract(t, files, {printed: false}))
}

test('under stripInternal, what the compiler leaves out of its declaration files is no part of the API', async t => {
  const found = await extracted(t, true)
  for (const id of internalIds) assert.ok(!found.has(id), `${id} is left out`)
  // An overload kept beside an @internal one, a type literal's member and a declaration file's are emitted, so stay.
  for (const id of publishedIds) assert.ok(found.has(id), `${id} is kept`)
})

test('without stripInternal, @internal declarations are the API, as the compiler emits them', async t => {
  const found = await extracted(t, false)
  for (const id of [...internalIds, ...publishedIds]) assert.ok(found.has(id), `${id} is kept`)
})

test('under stripInternal, removing an @internal member changes neither the API nor its printed text', async t => {
  const files = (source: string) => ({'tsconfig.json': tsconfig(true), 'src/index.ts': source})
  const before = await extract(t, files(options))
  const after = await extract(t, files('export interface ResolveOptions {\n  root: string\n}\n'))
  assert.deepEqual([...ids(before)].toSorted(), ['ResolveOptions', 'ResolveOptions:instance:root'])
  assert.deepEqual(printedTexts(before), printedTexts(after))
  assert.equal(printedTexts(before).get('ResolveOptions'), 'export interface ResolveOptions {\n}')
})
