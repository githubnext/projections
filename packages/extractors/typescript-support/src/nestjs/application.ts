import {readFileSync} from 'node:fs'
import {createRequire} from 'node:module'
import path from 'node:path'
import {withoutBom} from '../json/parse.js'
import type {Extraction} from '../types.js'
import type {ResolvedPackage} from '../toolchain.js'
import {compose} from './compose.js'
import {describe, nearest, slash, type NestModule, type SerializedGraph} from './model.js'

const LIMITATIONS = 'https://github.com/githubnext/projections/blob/main/docs/builtins/extractors/nestjs-di.md#limitations'

interface ApplicationContext {
  get: (token: unknown, options?: unknown) => unknown
  container?: {getModules: () => Map<string, NestModule>}
}
interface NestCore {
  NestFactory: {createApplicationContext: (module: unknown, options: Record<string, unknown>) => Promise<ApplicationContext>}
  SerializedGraph: unknown
  ModuleRef: unknown
  ApplicationConfig: unknown
}

export interface Application {
  root: string
  core: ResolvedPackage
  moduleFile: string
  moduleName: string
  entry: string | undefined
  include: string
}

/**
 * How Node runs `file`: as a native ES module (an `.mts` file, or one in a package whose `package.json` sets
 * `"type": "module"`), as CommonJS, or unknown when that `package.json` can't be read.
 */
type Format = {kind: 'module'; reason: string} | {kind: 'commonjs'} | {kind: 'unread'; problem: string}
function moduleFormat(root: string, file: string): Format {
  if (file.endsWith('.mts')) return {kind: 'module', reason: 'it is an .mts file'}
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

/** Whether loading failed because Node ran code as a native ES module, not for an unrelated reason such as a missing package. */
function esModuleFailure(error: unknown): boolean {
  const code = error instanceof Error && 'code' in error ? error.code : undefined
  return (
    code === 'ERR_REQUIRE_ESM' ||
    code === 'ERR_REQUIRE_ASYNC_MODULE' ||
    /is not defined in ES module scope|Cannot use import statement outside a module/u.test(describe(error))
  )
}

/** Loads the root module, composes it in preview mode with the repository's `@nestjs/core`, and reads its container. */
export async function composeApplication({root, core, moduleFile, moduleName, entry, include}: Application): Promise<Extraction> {
  const load = createRequire(path.join(core.directory, 'package.json'))
  const nest = load(core.directory) as NestCore
  let exported: Record<string, unknown>
  try {
    exported = createRequire(moduleFile)(moduleFile) as Record<string, unknown>
  } catch (error) {
    const relative = slash(path.relative(root, moduleFile))
    const format = moduleFormat(root, moduleFile)
    if (format.kind === 'module' && esModuleFailure(error)) {
      throw new Error(
        `nestjs-di cannot load ${relative}: ${format.reason}, so Node runs it as a native ES module, and nestjs-di loads applications only as CommonJS (${describe(error)}). ` +
          `Applications that run as native ES modules are not supported; see ${LIMITATIONS}`,
        {cause: error},
      )
    }
    const unread = format.kind === 'unread' ? ` (${format.problem})` : ''
    throw new Error(`Cannot load the root module ${relative}: ${describe(error)}${unread}`, {cause: error})
  }
  const rootClass = exported[moduleName]
  if (typeof rootClass !== 'function') {
    throw new TypeError(`${slash(path.relative(root, moduleFile))} does not export the module class ${moduleName}.`)
  }
  let application: ApplicationContext
  try {
    application = await nest.NestFactory.createApplicationContext(rootClass, {
      preview: true,
      snapshot: true,
      logger: false,
      abortOnError: false,
    })
  } catch (error) {
    throw new Error(`NestJS could not compose ${moduleName} in preview mode: ${describe(error)}`, {cause: error})
  }
  const graph = (application.get(nest.SerializedGraph, {strict: false}) as SerializedGraph).toJSON()
  if (graph.status === 'partial') throw new Error(`NestJS composed only part of ${moduleName}: ${JSON.stringify(graph.metadata ?? {})}`)
  const container = application.container
  if (!container) throw new Error('This @nestjs/core does not expose its container to the application context.')
  const coreProviders = new Set([nest.ModuleRef, nest.ApplicationConfig])
  return compose({
    root,
    rootName: moduleName,
    entry,
    include,
    nestVersion: core.version,
    graph,
    modules: [...container.getModules().values()],
    coreProviders,
  })
}
