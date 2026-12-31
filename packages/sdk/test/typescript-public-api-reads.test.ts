import assert from 'node:assert/strict'
import {cpSync, mkdirSync, rmSync, symlinkSync, writeFileSync} from 'node:fs'
import path from 'node:path'
import test, {type TestContext} from 'node:test'
import {
  analyze,
  build,
  defaults,
  type Extraction,
  type ExtractorContext,
} from '@githubnext/projections-sdk/extractors/typescript-public-api'
import {scratch, writeFiles, type Files} from './typescript-public-api/package.ts'

// The repository's root, where the workspace installs `typescript`, as a project's checkout would.
const checkout = path.resolve(import.meta.dirname, '../../..')
/** Enough characters to take a file past 32 MiB, the most the reader and the analysis read. */
const OVER_LIMIT = 32 * 1024 * 1024
const REVISION = {kind: 'commit', commit: 'fixture', ref: 'HEAD', dirty: false} as const
const DEFINITION = {id: 'api', extractor: 'typescript-public-api', renderer: 'api', inputs: {entrypoints: {'.': 'src/index.ts'}}}
const PACKAGE: Files = {
  'package.json': JSON.stringify({name: '@fixture/widgets', type: 'module'}),
  'tsconfig.json': JSON.stringify({compilerOptions: {strict: true, module: 'nodenext', target: 'es2022', noEmit: true}, include: ['src']}),
}

interface Revision {
  /** The revision's own files, as the runner lists them. */
  readonly files: Files
  /** Files on disk the revision doesn't list (Git ignores them, or a build wrote them). */
  readonly unlisted?: Files
  /** The definition's declared scope. */
  readonly scope?: readonly string[]
  /** The build outputs the definition declares. */
  readonly buildOutputs?: readonly string[]
}

/** The repository written to a new directory, and the context the built-in reads it with, the runner's request kept. */
function revision(t: TestContext, {files, unlisted = {}, scope, buildOutputs}: Revision): {root: string; context: ExtractorContext} {
  const parent = scratch(t, 'reads-')
  const root = path.join(parent, 'repository')
  writeFiles(root, {...files, ...unlisted})
  mkdirSync(path.join(root, 'node_modules'), {recursive: true})
  const listing = path.join(parent, 'files.json')
  writeFileSync(listing, JSON.stringify(Object.keys(files).toSorted()))
  const base = {
    protocolVersion: 0,
    projection: {id: 'api', definition: DEFINITION},
    capabilities: {trusted: false, network: false},
  } as const
  const request: ExtractorContext['input'] = {
    ...base,
    repository: {
      root,
      mode: 'materialized',
      revision: REVISION,
      files: {file: listing},
      ...(scope ? {scope: [...scope]} : {}),
      ...(buildOutputs ? {buildOutputs: [...buildOutputs]} : {}),
    },
  }
  const context: ExtractorContext = {
    extractor: 'typescript-public-api',
    files: Object.keys(files),
    toolchain: {checkout},
    input: {...base, repository: {root, mode: 'materialized', revision: REVISION}},
    request,
  }
  return {root, context}
}

/** The labels of what the built-in draws from `context`. */
async function labels(context: ExtractorContext): Promise<string[]> {
  const extraction: Extraction = await build(await analyze(context), defaults())
  return extraction.entities.map(entity => entity.label).toSorted()
}

const REEXPORTING = {...PACKAGE, 'src/index.ts': "export {made} from './generated.js'\nexport const own = 1\n"}
const GENERATED = {'src/generated.ts': 'export const made = 1\n'}

test("a file Git ignores isn't read, unless the definition declares it a build output", async t => {
  await assert.rejects(labels(revision(t, {files: REEXPORTING, unlisted: GENERATED}).context), /TS2307/u)
  const declared = revision(t, {files: REEXPORTING, unlisted: GENERATED, buildOutputs: ['src/generated.ts']})
  assert.deepEqual(await labels(declared.context), ['made', 'own'])
})

test("a file outside the declared scope isn't read", async t => {
  const files = {...PACKAGE, 'src/index.ts': "export {made} from '../shared/made.js'\n", 'shared/made.ts': 'export const made = 1\n'}
  const scope = ['package.json', 'tsconfig.json', 'src']
  await assert.rejects(labels(revision(t, {files, scope}).context), /TS2307/u)
  assert.deepEqual(await labels(revision(t, {files, scope: [...scope, 'shared']}).context), ['made'])
})

test("a link inside the repository isn't followed", async t => {
  const files = {...PACKAGE, 'src/index.ts': "export {made} from './linked/made.js'\n", 'shared/made.ts': 'export const made = 1\n'}
  const {root, context} = revision(t, {files})
  symlinkSync(path.join(root, 'shared'), path.join(root, 'src/linked'), 'junction')
  await assert.rejects(labels(context), /TS2307/u)
})

test('a declared entry point the reader refuses fails with its reason', async t => {
  const files = {...PACKAGE, 'src/index.ts': 'export const own = 1\n'}
  const {context} = revision(t, {files, scope: ['package.json', 'tsconfig.json', 'lib']})
  await assert.rejects(labels(context), /Cannot read TypeScript input \x60src\/index\.ts\x60: .*outside its declared scope/u)
})

test("a workspace package reached through node_modules is read under the revision's rules, its own links included", async t => {
  const files = {
    ...PACKAGE,
    'src/index.ts': "export {made} from 'shapes'\n",
    'packages/shapes/package.json': JSON.stringify({name: 'shapes', type: 'module', types: './types/index.d.ts'}),
    'packages/shapes/hidden/index.d.ts': 'export declare const made: number\n',
  }
  const direct = {
    ...files,
    'packages/shapes/package.json': JSON.stringify({name: 'shapes', type: 'module', types: './hidden/index.d.ts'}),
  }
  // As a workspace install links it: its own files resolve through the link.
  const installed = revision(t, {files: direct})
  symlinkSync(path.join(installed.root, 'packages/shapes'), path.join(installed.root, 'node_modules/shapes'), 'junction')
  assert.deepEqual(await labels(installed.context), ['made'])
  // A link of the package's own, which the reader refuses, isn't followed.
  const {root, context} = revision(t, {files})
  symlinkSync(path.join(root, 'packages/shapes'), path.join(root, 'node_modules/shapes'), 'junction')
  symlinkSync(path.join(root, 'packages/shapes/hidden'), path.join(root, 'packages/shapes/types'), 'junction')
  await assert.rejects(labels(context), /TS2307/u)
})

test("an entry point pattern matches only files the reader lists, so one outside the scope isn't required", async t => {
  const files = {...PACKAGE, 'src/public.ts': 'export const shown = 1\n', 'src/private.ts': 'export const hidden = 1\n'}
  const {context} = revision(t, {files, scope: ['package.json', 'tsconfig.json', 'src/public.ts']})
  const definition = {...DEFINITION, inputs: {entrypoints: {'./*': './src/*.ts'}}}
  const scoped = (input: ExtractorContext['input']): ExtractorContext['input'] => ({...input, projection: {id: 'api', definition}})
  const request = context.request ? scoped(context.request) : undefined
  assert.deepEqual(await labels({...context, input: scoped(context.input), ...(request ? {request} : {})}), ['shown'])
})

test('every link of a chain under node_modules is checked: none leaves the repository or skips the reader', async t => {
  const leaving = revision(t, {files: {...PACKAGE, 'src/index.ts': "export {made} from 'pkg'\n"}})
  const outside = path.join(path.dirname(leaving.root), 'outside')
  writeFiles(outside, {
    'package.json': JSON.stringify({name: 'pkg', type: 'module', types: './index.d.ts'}),
    'index.d.ts': 'export declare const made: number\n',
  })
  const modules = path.join(leaving.root, 'node_modules')
  symlinkSync(path.join(modules, 'bridge'), path.join(modules, 'pkg'), 'junction')
  symlinkSync(outside, path.join(modules, 'bridge'), 'junction')
  await assert.rejects(labels(leaving.context), /symlinks that leave the repository/u)
  const files = {
    ...PACKAGE,
    'src/index.ts': "export {made} from 'pkg'\n",
    'packages/shapes/package.json': JSON.stringify({name: 'pkg', type: 'module', types: './types/index.d.ts'}),
    'packages/shapes/hidden/index.d.ts': 'export declare const made: number\n',
  }
  const {root, context} = revision(t, {files})
  symlinkSync(path.join(root, 'node_modules/bridge'), path.join(root, 'node_modules/pkg'), 'junction')
  symlinkSync(path.join(root, 'packages/shapes'), path.join(root, 'node_modules/bridge'), 'junction')
  symlinkSync(path.join(root, 'packages/shapes/hidden'), path.join(root, 'packages/shapes/types'), 'junction')
  await assert.rejects(labels(context), /TS2307/u)
})

test(
  'a link under node_modules is followed as the file system follows it, a `..` in its target after the links before it',
  {skip: process.platform === 'win32' && 'a relative link needs privilege'},
  async t => {
    const files = {...PACKAGE, 'src/index.ts': "import {make} from 'pkg'\nexport const shape = make()\n"}
    const {root, context} = revision(t, {files})
    const manifest = JSON.stringify({name: 'pkg', type: 'module', types: './index.d.ts'})
    writeFiles(root, {
      'node_modules/store/deep/index.d.ts': 'export {}\n',
      'node_modules/store/safe/package.json': manifest,
      'node_modules/store/safe/index.d.ts': 'export declare function make(): {store: true}\n',
      'node_modules/safe/package.json': manifest,
      'node_modules/safe/index.d.ts': 'export declare function make(): {substituted: true}\n',
    })
    // `pkg` is `bridge/../safe`, and `bridge` is `store/deep`: the file system reads `store/safe`.
    symlinkSync('store/deep', path.join(root, 'node_modules/bridge'), 'dir')
    symlinkSync('bridge/../safe', path.join(root, 'node_modules/pkg'), 'dir')
    const extraction = await build(await analyze(context), defaults())
    const shape = extraction.entities.find(entity => entity.label === 'shape')
    assert.equal(shape?.data?.signature, 'shape: { store: true }')
  },
)

test(
  'a link target that goes through a file under node_modules leads nowhere, as the file system says',
  {skip: process.platform === 'win32' && 'a relative link needs privilege'},
  async t => {
    const files = {...PACKAGE, 'src/index.ts': "export {made} from 'pkg'\n"}
    const {root, context} = revision(t, {files})
    writeFiles(root, {
      'node_modules/bridge': 'not a folder\n',
      'node_modules/safe/package.json': JSON.stringify({name: 'pkg', type: 'module', types: './index.d.ts'}),
      'node_modules/safe/index.d.ts': 'export declare const made: number\n',
    })
    symlinkSync('bridge/../safe', path.join(root, 'node_modules/pkg'), 'dir')
    await assert.rejects(labels(context), /TS2307/u)
  },
)

test('a revision file over 32 MiB fails, as an installed one does, rather than reading as absent', async t => {
  const files = {...PACKAGE, 'src/index.ts': "export {made} from './big.js'\n", 'src/big.ts': 'export const made = 1\n'}
  const {root, context} = revision(t, {files})
  // One byte past the limit both the reader and the analysis hold a file to.
  writeFileSync(path.join(root, 'src/big.ts'), `export const made = 1\n//${'x'.repeat(OVER_LIMIT)}\n`)
  await assert.rejects(labels(context), /Input must be a regular file under 32 MiB: \x60src\/big\.ts\x60/u)
})

test("a workspace package reached through the checkout's node_modules is read as the revision lays it out", async t => {
  const manifest = JSON.stringify({name: 'shapes', type: 'module', types: './types/index.d.ts'})
  const files = {
    ...PACKAGE,
    'src/index.ts': "export {made} from 'shapes'\n",
    'packages/shapes/package.json': manifest,
    'packages/shapes/types/index.d.ts': 'export declare const made: number\n',
  }
  const {root, context} = revision(t, {files})
  // A materialized revision has no `node_modules`: its installed packages are the checkout's.
  rmSync(path.join(root, 'node_modules'), {recursive: true})
  const installed = path.join(path.dirname(root), 'checkout')
  writeFiles(installed, {
    'packages/shapes/package.json': manifest,
    'packages/shapes/hidden/index.d.ts': 'export declare const made: string\n',
  })
  cpSync(path.join(checkout, 'node_modules/typescript'), path.join(installed, 'node_modules/typescript'), {recursive: true})
  symlinkSync(path.join(installed, 'packages/shapes'), path.join(installed, 'node_modules/shapes'), 'junction')
  // The checkout's working copy differs: there `types` is a link, where the revision's is a folder it lists.
  symlinkSync(path.join(installed, 'packages/shapes/hidden'), path.join(installed, 'packages/shapes/types'), 'junction')
  assert.deepEqual(await labels({...context, toolchain: {checkout: installed}}), ['made'])
})
