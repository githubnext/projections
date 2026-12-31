import assert from 'node:assert/strict'
import {existsSync} from 'node:fs'
import {registerHooks} from 'node:module'
import {test} from 'node:test'
import ts from 'typescript'
import type {ExtractorContext} from '../src/shared.ts'
import type {Entity} from '../src/types.ts'
import type {Project} from '../src/typescript/model.ts'

// The helper's sources import each other as `.js`, as its bundle builds them; run from source, each is its `.ts`.
registerHooks({
  resolve(specifier, context, next) {
    if (specifier.startsWith('.') && specifier.endsWith('.js') && context.parentURL?.endsWith('.ts')) {
      const source = new URL(`${specifier.slice(0, -'.js'.length)}.ts`, context.parentURL)
      if (existsSync(source)) return next(source.href, context)
    }
    return next(specifier, context)
  },
})

const {renderer} = await import('../src/typescript/contracts.ts')
const {describeExport} = await import('../src/typescript/declaration.ts')
const {MemberNodes} = await import('../src/typescript/members.ts')

const ENTRY_FILE = '/virtual/index.ts'

function extractExports(source: string, typeOnly: boolean) {
  const options: ts.CompilerOptions = {target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ESNext, strict: true}
  const host = ts.createCompilerHost(options)
  const originalSource = host.getSourceFile.bind(host)
  host.getSourceFile = (fileName, languageVersion) =>
    fileName === ENTRY_FILE ? ts.createSourceFile(fileName, source, languageVersion) : originalSource(fileName, languageVersion)
  host.fileExists = fileName => fileName === ENTRY_FILE || ts.sys.fileExists(fileName)
  const program = ts.createProgram([ENTRY_FILE], options, host)
  const checker = program.getTypeChecker()
  const sourceFile = program.getSourceFile(ENTRY_FILE)
  assert.ok(sourceFile)
  const moduleSymbol = checker.getSymbolAtLocation(sourceFile)
  assert.ok(moduleSymbol)
  const exports = checker.getExportsOfModule(moduleSymbol)
  const render = renderer(checker, new Set(exports))
  const context: ExtractorContext = {
    extractor: 'typescript-public-api',
    files: [ENTRY_FILE],
    toolchain: {checkout: '/virtual'},
    input: {
      protocolVersion: 0,
      projection: {id: 'api', definition: {id: 'api', extractor: 'typescript-public-api', renderer: 'api', inputs: {}}},
      repository: {root: '/virtual', mode: 'materialized', revision: {kind: 'working-tree', ref: 'HEAD', commit: 'fixture', dirty: false}},
      capabilities: {trusted: false, network: false},
    },
  }
  const project: Project = {
    context,
    root: '/virtual',
    texts: new Map([[ENTRY_FILE, source]]),
    packages: [],
    programs: [program],
    errors: [],
    sources: [{source: sourceFile, checker}],
    libraries: '',
    read: file => (file === ENTRY_FILE ? source : undefined),
    realpath: file => file,
    readDirectory: () => [],
    reader: {files: () => [], exists: () => false, isDir: () => false, readText: () => ''},
  }
  return new Map(
    exports.map(symbol => {
      const declaration = symbol.valueDeclaration ?? symbol.declarations?.[0]
      assert.ok(declaration)
      const description = describeExport(checker, render, symbol, symbol.name, declaration, typeOnly)
      const members: Entity[] = []
      if (description.structured) {
        const nodes = new MemberNodes(project, checker, render, (_from, member) => {
          members.push(member)
        })
        nodes.add(`ts-api:pkg:.:${symbol.name}`, symbol, declaration, description.declared, typeOnly)
      }
      return [symbol.name, {description, members}] as const
    }),
  )
}

test('typeOnly exports omit companion statics, values, call signatures and merged namespace members', () => {
  const source = [
    'export interface ObjectCompanion { readonly id: string }',
    'export const ObjectCompanion = { create(id: string): ObjectCompanion { return { id } } }',
    'export interface PrimitiveCompanion { readonly id: string }',
    'export const PrimitiveCompanion = 1',
    'export interface CallableCompanion { readonly id: string }',
    'export const CallableCompanion: { (): CallableCompanion; call: string } = Object.assign(() => ({ id: "1" }), { call: "ok" })',
    'export function run(input: string): string { return input }',
    'export namespace run { export const version: number = 1 }',
  ].join('\n')

  const runtime = extractExports(source, false)
  const typeOnly = extractExports(source, true)

  const runtimeObj = runtime.get('ObjectCompanion')
  const typeOnlyObj = typeOnly.get('ObjectCompanion')
  assert.ok(runtimeObj)
  assert.ok(typeOnlyObj)
  assert.equal(runtimeObj.description.isType, false)
  assert.equal(typeOnlyObj.description.isType, true)
  assert.notEqual(runtimeObj.description.surface, typeOnlyObj.description.surface)
  assert.deepEqual(
    runtimeObj.members.map(m => m.id),
    ['ts-api:pkg:.:ObjectCompanion:instance:id', 'ts-api:pkg:.:ObjectCompanion:static:create'],
  )
  assert.deepEqual(
    typeOnlyObj.members.map(m => m.id),
    ['ts-api:pkg:.:ObjectCompanion:instance:id'],
  )

  const runtimePrim = runtime.get('PrimitiveCompanion')
  const typeOnlyPrim = typeOnly.get('PrimitiveCompanion')
  assert.ok(runtimePrim)
  assert.ok(typeOnlyPrim)
  assert.equal(runtimePrim.description.isType, false)
  assert.equal(typeOnlyPrim.description.isType, true)
  assert.deepEqual(runtimePrim.members.map(m => m.id).toSorted(), [
    'ts-api:pkg:.:PrimitiveCompanion:instance:id',
    'ts-api:pkg:.:PrimitiveCompanion:value',
  ])
  assert.deepEqual(
    typeOnlyPrim.members.map(m => m.id),
    ['ts-api:pkg:.:PrimitiveCompanion:instance:id'],
  )

  const runtimeCall = runtime.get('CallableCompanion')
  const typeOnlyCall = typeOnly.get('CallableCompanion')
  assert.ok(runtimeCall)
  assert.ok(typeOnlyCall)
  assert.equal(runtimeCall.description.isType, false)
  assert.equal(typeOnlyCall.description.isType, true)
  assert.deepEqual(
    runtimeCall.members.map(m => m.id),
    [
      'ts-api:pkg:.:CallableCompanion:static-call',
      'ts-api:pkg:.:CallableCompanion:instance:id',
      'ts-api:pkg:.:CallableCompanion:static:call',
    ],
  )
  assert.deepEqual(
    typeOnlyCall.members.map(m => m.id),
    ['ts-api:pkg:.:CallableCompanion:instance:id'],
  )

  const runtimeRun = runtime.get('run')
  const typeOnlyRun = typeOnly.get('run')
  assert.ok(runtimeRun)
  assert.ok(typeOnlyRun)
  assert.equal(runtimeRun.description.isType, false)
  assert.equal(runtimeRun.description.structured, true)
  assert.deepEqual(
    runtimeRun.members.map(m => m.id),
    ['ts-api:pkg:.:run:static:version'],
  )
  assert.equal(typeOnlyRun.description.isType, true)
  assert.equal(typeOnlyRun.description.structured, false)
  assert.deepEqual(typeOnlyRun.members, [])
})
