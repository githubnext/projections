import assert from 'node:assert/strict'
import {existsSync} from 'node:fs'
import {registerHooks} from 'node:module'
import {performance} from 'node:perf_hooks'
import {test} from 'node:test'
import ts from 'typescript'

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

const {isTypeOnlyExport} = await import('../src/typescript/type-only.ts')

const DIAMOND_LEVELS = 24
const MAX_WALK_MS = 1000

function createVirtualProgram(files: ReadonlyMap<string, string>, rootFile: string) {
  const options: ts.CompilerOptions = {
    target: ts.ScriptTarget.ES2022,
    module: ts.ModuleKind.ESNext,
    moduleResolution: ts.ModuleResolutionKind.Bundler,
    strict: true,
  }
  const host = ts.createCompilerHost(options)
  const originalSource = host.getSourceFile.bind(host)
  host.getSourceFile = (fileName, languageVersion) => {
    const content = files.get(fileName)
    return content === undefined ? originalSource(fileName, languageVersion) : ts.createSourceFile(fileName, content, languageVersion)
  }
  host.fileExists = fileName => files.has(fileName) || ts.sys.fileExists(fileName)
  host.readFile = fileName => files.get(fileName) ?? ts.sys.readFile(fileName)
  host.directoryExists = directory => directory === '/v' || ts.sys.directoryExists(directory)
  const program = ts.createProgram([...files.keys()], options, host)
  const checker = program.getTypeChecker()
  const sourceFile = program.getSourceFile(rootFile)
  assert.ok(sourceFile)
  const moduleSymbol = checker.getSymbolAtLocation(sourceFile)
  assert.ok(moduleSymbol)
  return {checker, moduleSymbol}
}

function buildCyclicDiamondFiles(baseContent: string, levels: number): Map<string, string> {
  const files = new Map<string, string>()
  files.set('/v/leaf.ts', 'export class Widget { id = 1 }\n')
  files.set('/v/base.ts', baseContent)
  for (let index = 0; index < levels; index += 1) {
    const next = index === 0 ? './base' : `./d${index - 1}`
    files.set(`/v/a${index}.ts`, `export * from "${next}"\n`)
    files.set(`/v/b${index}.ts`, `export * from "${next}"\n`)
    files.set(`/v/d${index}.ts`, `export * from "./a${index}"\nexport * from "./b${index}"\n`)
  }
  files.set('/v/index.ts', `export * from "./d${levels - 1}"\n`)
  return files
}

test('cyclic diamond re-export chains finish linearly for type-only, runtime, and mixed paths', () => {
  const typeOnlyGraph = createVirtualProgram(
    buildCyclicDiamondFiles('export type * from "./leaf"\nexport * from "./index"\n', DIAMOND_LEVELS),
    '/v/index.ts',
  )
  const startTypeOnly = performance.now()
  assert.equal(isTypeOnlyExport(typeOnlyGraph.checker, typeOnlyGraph.moduleSymbol, 'Widget'), true)
  const typeOnlyMs = performance.now() - startTypeOnly
  assert.ok(typeOnlyMs < MAX_WALK_MS, `Expected linear walk (< ${MAX_WALK_MS}ms), took ${typeOnlyMs.toFixed(1)}ms`)

  // Control: a runtime path at the bottom of the same cyclic diamond chain stays runtime (not type-only).
  const runtimeGraph = createVirtualProgram(
    buildCyclicDiamondFiles('export * from "./leaf"\nexport * from "./index"\n', DIAMOND_LEVELS),
    '/v/index.ts',
  )
  const startRuntime = performance.now()
  assert.equal(isTypeOnlyExport(runtimeGraph.checker, runtimeGraph.moduleSymbol, 'Widget'), false)
  const runtimeMs = performance.now() - startRuntime
  assert.ok(runtimeMs < MAX_WALK_MS, `Expected linear walk (< ${MAX_WALK_MS}ms), took ${runtimeMs.toFixed(1)}ms`)

  // Control: mixed type-only + runtime paths at the bottom resolve to runtime (value path wins).
  const mixedGraph = createVirtualProgram(
    buildCyclicDiamondFiles('export type * from "./leaf"\nexport * from "./leaf"\nexport * from "./index"\n', DIAMOND_LEVELS),
    '/v/index.ts',
  )
  assert.equal(isTypeOnlyExport(mixedGraph.checker, mixedGraph.moduleSymbol, 'Widget'), false)

  // Control: pure diamond cycle with a type-only branch on only one side of an intermediate diamond still reports type-only.
  const partialTypeFiles = buildCyclicDiamondFiles('export * from "./index"\n', 4)
  partialTypeFiles.set('/v/a2.ts', 'export * from "./d1"\nexport type * from "./leaf"\n')
  const partialGraph = createVirtualProgram(partialTypeFiles, '/v/index.ts')
  assert.equal(isTypeOnlyExport(partialGraph.checker, partialGraph.moduleSymbol, 'Widget'), true)
})
