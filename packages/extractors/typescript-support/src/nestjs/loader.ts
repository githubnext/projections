import {readFileSync} from 'node:fs'
import {createRequire, isBuiltin} from 'node:module'
import type * as NodeModule from 'node:module'
import path from 'node:path'
import {fileURLToPath, pathToFileURL} from 'node:url'
import ts from 'typescript'
import {withoutBom} from '../json/parse.js'
import {describe, nearest, slash, sourceFile, within} from './model.js'

/**
 * Compiler options for loading the application: the project's tsconfig, emitting
 * CommonJS with the legacy decorators and decorator metadata Nest requires.
 */
export function compilerOptions(root: string, configured: string | undefined, directory: string): ts.CompilerOptions {
  const file = configured ?? nearest(root, directory, 'tsconfig.json')
  let options: ts.CompilerOptions = {}
  if (file) {
    const read = ts.readConfigFile(file, name => ts.sys.readFile(name))
    if (read.error && configured) {
      throw new Error(`Cannot read ${slash(path.relative(root, file))}: ${ts.flattenDiagnosticMessageText(read.error.messageText, '\n')}`)
    }
    // A base config extended from an uninstalled package is not fatal: only module
    // resolution and decorator emit matter here, and those are set below.
    if (!read.error) options = ts.parseJsonConfigFileContent(read.config, ts.sys, path.dirname(file)).options
  }
  return {
    ...options,
    module: ts.ModuleKind.CommonJS,
    moduleResolution: options.moduleResolution ?? ts.ModuleResolutionKind.Node10,
    target: options.target ?? ts.ScriptTarget.ES2021,
    experimentalDecorators: true,
    emitDecoratorMetadata: true,
    sourceMap: false,
    inlineSourceMap: false,
    inlineSources: false,
    declaration: false,
    declarationMap: false,
    noEmit: false,
    isolatedModules: true,
    verbatimModuleSyntax: false,
  }
}

interface ModuleClass {
  _resolveFilename: (request: string, parent: unknown, isMain: boolean, options?: unknown) => string
  _extensions: Record<string, (module: {_compile: (code: string, file: string) => void}, file: string) => void>
  _nodeModulePaths: (directory: string) => string[]
  isBuiltin: (request: string) => boolean
  registerHooks?: typeof NodeModule.registerHooks
}

const Module = createRequire(import.meta.url)('node:module') as ModuleClass

/**
 * How Node runs `file`: as a native ES module (an `.mts` file, or one in a package whose `package.json` sets
 * `"type": "module"`), as CommonJS, or as CommonJS when that `package.json` can't be read, with the problem.
 */
export type Format = {kind: 'module'; reason: string} | {kind: 'commonjs'} | {kind: 'unread'; problem: string}
export function moduleFormat(root: string, file: string): Format {
  if (file.endsWith('.mts')) return {kind: 'module', reason: 'it is an .mts file'}
  if (file.endsWith('.cts')) return {kind: 'commonjs'}
  const manifest = nearest(root, path.dirname(file), 'package.json')
  if (!manifest) return {kind: 'commonjs'}
  const relative = slash(path.relative(root, manifest))
  let parsed: unknown
  try {
    parsed = JSON.parse(withoutBom(readFileSync(manifest, 'utf8')))
  } catch (error) {
    return {kind: 'unread', problem: `${relative} cannot be read: ${describe(error)}`}
  }
  return typeof parsed === 'object' && parsed !== null && 'type' in parsed && parsed.type === 'module'
    ? {kind: 'module', reason: `${relative} sets "type": "module"`}
    : {kind: 'commonjs'}
}

/**
 * How repository sources name each other and their packages. Revisions are materialized without `node_modules`, so
 * packages resolve from the same relative location in the repository checkout, and never above it.
 */
function resolution(root: string, checkout: string, options: ts.CompilerOptions) {
  return {
    bare: (request: string): boolean => !request.startsWith('.') && !path.isAbsolute(request) && !request.startsWith('file:'),
    /** Where a repository source sits in the checkout, whose `node_modules` its packages resolve from. */
    inCheckout: (file: string): string | undefined => {
      if (within(checkout, file)) return file
      if (within(root, file)) return path.join(checkout, path.relative(root, file))
      return undefined
    },
    /** The repository source `request` names as TypeScript resolves it: a `.js` specifier, an alias or a directory. */
    viaCompiler: (request: string, parent: string): string | undefined => {
      const resolved = ts.resolveModuleName(request, parent, options, ts.sys).resolvedModule?.resolvedFileName
      if (!resolved || resolved.endsWith('.d.ts') || !sourceFile.test(resolved)) return undefined
      const file = path.resolve(resolved)
      return within(root, file) && !file.split(path.sep).includes('node_modules') ? file : undefined
    },
    aliases: options.paths !== undefined || options.baseUrl !== undefined,
    /** Whether `file` is one of the application's own sources rather than an installed package. */
    source: (file: string): boolean => within(root, file) && !file.split(path.sep).includes('node_modules'),
  }
}

/**
 * Loads repository TypeScript with the repository's own compiler, as CommonJS. Revisions are materialized without
 * `node_modules`, so packages resolve from the same relative location in the repository checkout, and never above it.
 */
export function installLoader(root: string, checkout: string, options: ts.CompilerOptions): () => void {
  const original = Module._resolveFilename
  const previous = Module._extensions['.ts']
  const {bare, inCheckout, viaCompiler, aliases} = resolution(root, checkout, options)
  Module._resolveFilename = function (this: unknown, request, parent, isMain, resolveOptions) {
    const from = (parent as {filename?: string} | undefined)?.filename
    if (!from || Module.isBuiltin(request)) return original.call(this, request, parent, isMain, resolveOptions)
    if (bare(request)) {
      // Path aliases (tsconfig `paths`, or modules under `baseUrl`) name repository sources.
      if (aliases && within(root, from)) {
        const aliased = viaCompiler(request, from)
        if (aliased) return aliased
      }
      const mapped = inCheckout(from)
      if (mapped) {
        const paths = Module._nodeModulePaths(path.dirname(mapped)).filter(directory => within(checkout, directory))
        return original.call(this, request, {id: mapped, filename: mapped, paths}, isMain, resolveOptions)
      }
      return original.call(this, request, parent, isMain, resolveOptions)
    }
    try {
      return original.call(this, request, parent, isMain, resolveOptions)
    } catch (error) {
      // ECMAScript-style specifiers (`./orders.service.js`) name TypeScript sources.
      const compiled = within(root, from) ? viaCompiler(request, from) : undefined
      if (compiled) return compiled
      throw error
    }
  }
  Module._extensions['.ts'] = (module, file) => {
    const output = ts.transpileModule(readFileSync(file, 'utf8'), {compilerOptions: options, fileName: file, reportDiagnostics: false})
    module._compile(output.outputText, file)
  }
  return () => {
    Module._resolveFilename = original
    if (previous) Module._extensions['.ts'] = previous
    else delete Module._extensions['.ts']
  }
}

/** The Node.js releases whose `module.registerHooks` loads an application that runs as native ES modules. */
export const MODULE_HOOKS = 'Node.js 22.15 or newer'

/**
 * Loads repository TypeScript with the repository's own compiler as Node runs it: each source as a native ES module
 * or as CommonJS by its extension and its package's `"type"`, through `module.registerHooks`, which reaches both
 * `import` and `require`. `options` are the CommonJS ones {@link compilerOptions} gives; an ES module keeps its
 * `import`, `export`, `import.meta` and top-level `await`. `loaded` lists each source it compiled, as its URL.
 * `undefined` when this Node.js has no `registerHooks`.
 */
export function installModuleHooks(
  root: string,
  checkout: string,
  options: ts.CompilerOptions,
): {restore: () => void; loaded: string[]} | undefined {
  if (typeof Module.registerHooks !== 'function') return undefined
  const {bare, inCheckout, viaCompiler, aliases, source} = resolution(root, checkout, options)
  const module: ts.CompilerOptions = {...options, module: ts.ModuleKind.ESNext}
  const file = (url: string | undefined): string | undefined => (url?.startsWith('file:') ? fileURLToPath(url) : undefined)
  const loaded: string[] = []
  const hooks = Module.registerHooks({
    resolve(specifier, context, nextResolve) {
      const from = file(context.parentURL)
      if (!from || isBuiltin(specifier) || !source(from)) return nextResolve(specifier, context)
      const found = (resolved: string) => ({url: pathToFileURL(resolved).href, shortCircuit: true})
      if (bare(specifier)) {
        // Path aliases (tsconfig `paths`, or modules under `baseUrl`) name repository sources.
        const aliased = aliases ? viaCompiler(specifier, from) : undefined
        if (aliased) return found(aliased)
        const mapped = inCheckout(from)
        const resolved = nextResolve(specifier, mapped ? {...context, parentURL: pathToFileURL(mapped).href} : context)
        const target = file(resolved.url)
        if (target && !within(checkout, target) && !within(root, target)) {
          throw Object.assign(
            new Error(
              `Cannot find package '${specifier}' imported from ${from}: it resolves to ${target}, outside the repository checkout`,
            ),
            {code: 'ERR_MODULE_NOT_FOUND'},
          )
        }
        return resolved
      }
      try {
        return nextResolve(specifier, context)
      } catch (error) {
        // ECMAScript-style specifiers (`./orders.service.js`), and the extensionless or directory ones TypeScript
        // accepts, name TypeScript sources.
        const compiled = viaCompiler(specifier, from)
        if (compiled) return found(compiled)
        throw error
      }
    },
    load(url, context, nextLoad) {
      const compiled = file(url)
      if (!compiled || !sourceFile.test(compiled) || compiled.endsWith('.d.ts') || !source(compiled)) return nextLoad(url, context)
      const format = moduleFormat(root, compiled).kind === 'module' ? 'module' : 'commonjs'
      const output = ts.transpileModule(readFileSync(compiled, 'utf8'), {
        compilerOptions: format === 'module' ? module : options,
        fileName: compiled,
        reportDiagnostics: false,
      })
      if (!loaded.includes(url)) loaded.push(url)
      return {format, source: output.outputText, shortCircuit: true}
    },
  })
  return {restore: () => hooks.deregister(), loaded}
}

/** Application code may print while it loads; stdout carries only the extraction. */
export async function quietly<T>(action: () => Promise<T>): Promise<T> {
  // eslint-disable-next-line @typescript-eslint/unbound-method -- kept to be put back, never called
  const write = process.stdout.write
  process.stdout.write = process.stderr.write.bind<typeof process.stdout.write>(process.stderr)
  try {
    return await action()
  } finally {
    process.stdout.write = write
  }
}
