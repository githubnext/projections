import assert from 'node:assert/strict'
import {spawnSync} from 'node:child_process'
import {cpSync, symlinkSync, writeFileSync} from 'node:fs'
import path from 'node:path'
import {fileURLToPath} from 'node:url'
import test, {type TestContext} from 'node:test'
import ts from 'typescript'
import {
  analyze,
  type Extraction,
  type ExtractorContext,
  type Json,
  revisionHost,
} from '@githubnext/projections-sdk/extractors/typescript-public-api'
import {extractAt, scratch, writeFiles, type Files} from './typescript-public-api/package.ts'

const COMPOSITE = {strict: true, module: 'nodenext', target: 'es2022', composite: true, declaration: true, outDir: 'dist', rootDir: 'src'}

/** A package whose entry point infers its types from a project it references, which nothing has built. */
const REFERENCING: Files = {
  'package.json': JSON.stringify({name: '@fixture/widgets', type: 'module'}),
  'tsconfig.json': JSON.stringify({compilerOptions: COMPOSITE, include: ['src'], references: [{path: './core'}]}),
  'src/index.ts': "import {make} from '../core/src/index.js'\nexport const point = make()\n",
  'core/package.json': JSON.stringify({name: '@fixture/core', type: 'module'}),
  'core/tsconfig.json': JSON.stringify({compilerOptions: COMPOSITE, include: ['src']}),
  'core/src/index.ts': 'export function make(): {x: number; y: number} {\n  return {x: 1, y: 2}\n}\n',
}

/** Each entity's `contract.printed`, by its ID. */
function printedTexts(extraction: Extraction): Map<string, Json | undefined> {
  return new Map(
    extraction.entities.map(entity => {
      const contract = entity.data?.contract
      const facts = typeof contract === 'object' && contract !== null && !Array.isArray(contract) ? contract : {}
      return [entity.id, facts.printed]
    }),
  )
}

// The repository's root, where the workspace installs `typescript`, as a project's checkout would.
const checkout = path.resolve(import.meta.dirname, '../../..')
const REVISION = {kind: 'commit', commit: 'fixture', ref: 'HEAD', dirty: false} as const
const DEFINITION = {id: 'api', extractor: 'typescript-public-api', renderer: 'api', inputs: {entrypoints: {'.': 'src/index.ts'}}}

/** The context the built-in reads the repository at `root` with, whose own files are `listed`. */
function contextAt(root: string, listed: string[], request?: ExtractorContext['input']): ExtractorContext {
  return {
    extractor: 'typescript-public-api',
    files: listed,
    toolchain: {checkout},
    input: {
      protocolVersion: 0,
      projection: {id: 'api', definition: DEFINITION},
      repository: {root, mode: 'materialized', revision: REVISION},
      capabilities: {trusted: false, network: false},
    },
    ...(request ? {request} : {}),
  }
}

/** `files` written to a new repository in a new directory (`parent`), with room outside it beside it (`outside`). */
function repository(t: TestContext, files: Files): {root: string; parent: string; outside: string; listed: string[]} {
  const parent = scratch(t, 'host-')
  const root = path.join(parent, 'repository')
  writeFiles(root, files)
  return {root, parent, outside: path.join(parent, 'outside'), listed: Object.keys(files)}
}

const POINT = 'export declare const point: {\n    x: number;\n    y: number;\n};'

test("files on disk that aren't the revision's don't change the published API, and project references resolve", async t => {
  const {root, parent, listed} = repository(t, REFERENCING)
  const before = await extractAt(root, listed)
  assert.equal(printedTexts(before).get('ts-api:%40fixture%2Fwidgets:.:point'), POINT)
  // A stale build of the referenced project, which Git ignores, and types in an ancestor's `node_modules`.
  writeFiles(root, {'core/dist/index.d.ts': 'export declare function make(): {stale: true};\n'})
  writeFiles(parent, {'node_modules/@types/stray/index.d.ts': 'declare const stray: {stray: true};\n'})
  assert.deepEqual(await extractAt(root, listed), before)
})

test('a link out of the repository is never followed', async t => {
  const {root, outside, listed} = repository(t, REFERENCING)
  const before = await extractAt(root, listed)
  writeFiles(outside, {'index.d.ts': 'export declare function make(): {secret: true};\n'})
  symlinkSync(outside, path.join(root, 'core/dist'), 'junction')
  const after = await extractAt(root, listed)
  assert.deepEqual(after, before)
  assert.doesNotMatch(JSON.stringify(after), /secret/u)
})

const DEPENDENT: Files = {
  'package.json': JSON.stringify({name: '@fixture/widgets', type: 'module'}),
  'tsconfig.json': JSON.stringify({compilerOptions: {strict: true, module: 'nodenext', target: 'es2022', noEmit: true}, include: ['src']}),
}

test("an installed dependency's types still resolve, from the revision's node_modules", async t => {
  const {root, listed} = repository(t, {...DEPENDENT, 'src/index.ts': "import {make} from 'shapes'\nexport const shape = make()\n"})
  // Installed, so not one of the revision's files.
  writeFiles(root, {
    'node_modules/shapes/package.json': JSON.stringify({name: 'shapes', type: 'module', types: 'index.d.ts'}),
    'node_modules/shapes/index.d.ts': 'export interface Shape {sides: number}\nexport declare function make(): Shape;\n',
  })
  const printed = printedTexts(await extractAt(root, listed))
  assert.equal(printed.get('ts-api:%40fixture%2Fwidgets:.:shape'), 'export declare const shape: import("shapes").Shape;')
})

test("an installed dependency's types still resolve, from the checkout", async t => {
  const source =
    "import {createScanner, ScriptTarget} from 'typescript'\nexport const scanner = createScanner(ScriptTarget.Latest, false)\n"
  const {root, listed} = repository(t, {...DEPENDENT, 'src/index.ts': source})
  const printed = printedTexts(await extractAt(root, listed))
  assert.equal(printed.get('ts-api:%40fixture%2Fwidgets:.:scanner'), 'export declare const scanner: import("typescript").Scanner;')
  // The analysis knows the checkout's package where the revision would hold it, so the host resolves it there.
  const analysis = await analyze(contextAt(root, listed))
  const [program] = analysis.project.programs
  assert.ok(program)
  const host = revisionHost(analysis, program)
  const named = analysis.project.root
  assert.equal(host.directoryExists(path.join(named, 'node_modules/typescript')), true)
  const resolved = ts.resolveModuleName('typescript', path.join(named, 'src/index.ts'), program.getCompilerOptions(), host)
  const file = resolved.resolvedModule?.resolvedFileName
  assert.ok(file !== undefined)
  assert.equal(host.served(file), 'analysis')
})

test('a revision host serves what the analysis read and the revision files the request allows, and nothing else', async t => {
  const {root, parent, outside, listed} = repository(t, {
    ...REFERENCING,
    'notes/plan.md': '# Plan\n',
    'docs/guide.md': '# Guide\n',
  })
  writeFiles(root, {'core/dist/index.d.ts': 'export declare const built: true;\n'})
  writeFiles(outside, {'linked/index.d.ts': 'export declare const secret: true;\n'})
  writeFiles(parent, {'node_modules/@types/stray/index.d.ts': 'declare const stray: true;\n'})
  symlinkSync(path.join(outside, 'linked'), path.join(root, 'src/linked'), 'junction')
  // The revision's own files, as the runner lists them: the stale build isn't one.
  const listing = path.join(outside, 'files.json')
  writeFileSync(listing, JSON.stringify(listed.toSorted()))
  const request: ExtractorContext['input'] = {
    protocolVersion: 0,
    projection: {id: 'api', definition: DEFINITION},
    repository: {
      root,
      mode: 'materialized',
      revision: REVISION,
      files: {file: listing},
      scope: ['src', 'core', 'notes', 'package.json', 'tsconfig.json'],
    },
    capabilities: {trusted: false, network: false},
  }
  const context = contextAt(root, listed, request)
  const analysis = await analyze(context)
  const [program] = analysis.project.programs
  assert.ok(program)
  const host = revisionHost(analysis, program)
  // As the compiler names them: from the root's real path, which on Windows spells out the short names a temporary
  // directory's path may have. The host serves no other spelling of a file, as it serves nothing outside the project.
  const named = analysis.project.root
  const at = (file: string) => path.join(named, file)
  const beside = (file: string) => path.join(path.dirname(named), file)
  const library = ts.getDefaultLibFilePath(program.getCompilerOptions())
  assert.equal(host.served(library), 'library')
  assert.equal(host.served(at('src/index.ts')), 'analysis')
  assert.equal(host.getSourceFile(at('src/index.ts'), ts.ScriptTarget.Latest), program.getSourceFile(at('src/index.ts')))
  assert.equal(host.served(at('notes/plan.md')), 'revision')
  assert.equal(host.readFile(at('notes/plan.md')), '# Plan\n')
  // Outside the scope, ignored by Git, through a link, and outside the repository.
  for (const refused of [
    at('docs/guide.md'),
    at('core/dist/index.d.ts'),
    at('src/linked/index.d.ts'),
    beside('outside/linked/index.d.ts'),
  ]) {
    assert.equal(host.served(refused), undefined, refused)
    assert.equal(host.fileExists(refused), false, refused)
    assert.equal(host.readFile(refused), undefined, refused)
  }
  assert.equal(host.directoryExists(at('src')), true)
  assert.equal(host.directoryExists(at('core/dist')), false)
  assert.equal(host.directoryExists(beside('node_modules/@types')), false)
  assert.equal(host.fileExists(beside('node_modules/@types/stray/index.d.ts')), false)
  const directories = host.getDirectories(named)
  for (const directory of ['core', 'notes', 'src']) assert.ok(directories.includes(directory), directory)
  assert.ok(!directories.includes('docs'))
  assert.throws(() => host.writeFile(at('src/index.d.ts'), '', false), /writes nothing/u)
})

test("without the runner's request, a revision host reads only the files the context lists", async t => {
  const {root, listed} = repository(t, {...REFERENCING, 'notes/plan.md': '# Plan\n'})
  writeFiles(root, {'notes/stale.md': '# Stale\n', 'built/index.d.ts': 'export {}\n'})
  const analysis = await analyze(contextAt(root, listed))
  const [program] = analysis.project.programs
  assert.ok(program)
  const host = revisionHost(analysis, program)
  // As the compiler names them, from the root's real path.
  const named = analysis.project.root
  assert.equal(host.served(path.join(named, 'notes/plan.md')), 'revision')
  assert.equal(host.served(path.join(named, 'notes/stale.md')), undefined)
  assert.equal(host.directoryExists(path.join(named, 'built')), false)
})

// The runner's preload for an extractor it runs with `node`, which maps `@githubnext/projections-sdk/extractor` to its own.
const preload = fileURLToPath(new URL('../../cli/node/register.cjs', import.meta.url))

test("a custom extractor's revision host reads a nested project's files through the runner's listing and scope", t => {
  const parent = scratch(t, 'host-run-')
  const root = path.join(parent, 'repository')
  const widget: Files = {
    'packages/widget/package.json': JSON.stringify({name: '@fixture/widget', type: 'module'}),
    'packages/widget/tsconfig.json': JSON.stringify({compilerOptions: {strict: true, module: 'nodenext', target: 'es2022', noEmit: true}}),
    'packages/widget/src/index.ts': 'export const size = 1\n',
    'packages/widget/notes.md': '# Notes\n',
  }
  writeFiles(root, {...widget, 'packages/widget/stale.md': '# Stale\n'})
  // The repository is its own checkout, with the compiler installed in the project, where it's resolved from.
  const compiler = path.join(root, 'packages/widget/node_modules/typescript')
  cpSync(path.join(checkout, 'node_modules/typescript'), compiler, {recursive: true, dereference: true})
  const listing = path.join(parent, 'files.json')
  writeFileSync(listing, JSON.stringify(Object.keys(widget).toSorted()))
  const input = {
    protocolVersion: 0,
    projection: {id: 'api', definition: {...DEFINITION, extractor: {command: ['node', 'extractor.mjs']}}},
    repository: {
      root,
      project: 'packages/widget',
      mode: 'materialized',
      revision: REVISION,
      checkout: root,
      files: {file: listing},
      scope: ['packages/widget'],
    },
    capabilities: {trusted: false, network: false},
  }
  // A stage that asks the host what it serves, and says so on stderr.
  const script = `import path from 'node:path'
import {defaults, revisionHost, run, TYPESCRIPT_PUBLIC_API} from '@githubnext/projections-sdk/extractors/typescript-public-api'
const probe = {name: 'probe/host', run(context) {
  const {analysis} = context.analysis
  const host = revisionHost(analysis, analysis.project.programs[0])
  const at = file => path.join(analysis.project.root, file)
  process.stderr.write('HOST' + JSON.stringify({notes: host.served(at('notes.md')) ?? null, stale: host.served(at('stale.md')) ?? null, directories: host.getDirectories(analysis.project.root)}) + '\\n')
}}
await run(options => defaults(options).after(TYPESCRIPT_PUBLIC_API.STRIP_INTERNAL, probe))`
  const ran = spawnSync(process.execPath, ['--require', preload, '--input-type=module', '--eval', script], {
    // Where the workspace's packages resolve from; the request names the repository.
    cwd: import.meta.dirname,
    input: JSON.stringify(input),
    encoding: 'utf8',
    // An extractor that never exits fails here rather than hanging the suite.
    timeout: 60_000,
  })
  assert.equal(ran.status, 0, ran.stderr)
  const line = ran.stderr.split('\n').find(each => each.startsWith('HOST'))
  assert.ok(line !== undefined, ran.stderr)
  const seen: unknown = JSON.parse(line.slice('HOST'.length))
  assert.ok(typeof seen === 'object' && seen !== null)
  assert.equal(Reflect.get(seen, 'notes'), 'revision')
  assert.equal(Reflect.get(seen, 'stale'), null)
  const directories: unknown = Reflect.get(seen, 'directories')
  assert.ok(Array.isArray(directories))
  // The project's own folders, by their names in it: never the project's path again below it.
  assert.ok(directories.includes('src'))
  assert.ok(!directories.includes('packages'))
})
