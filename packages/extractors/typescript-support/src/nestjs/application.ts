import {createRequire} from 'node:module'
import path from 'node:path'
import {fileURLToPath, pathToFileURL} from 'node:url'
import type {Extraction} from '../types.js'
import type {ResolvedPackage} from '../toolchain.js'
import {compose} from './compose.js'
import type {Format} from './loader.js'
import {describe, slash, type NestModule, type SerializedGraph} from './model.js'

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
  /** How Node runs the root module: an ES module is imported, anything else required. */
  format: Format
  /** The URLs of the repository sources the module hooks compiled, filled in as the root module loads. */
  loaded: string[]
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

/**
 * Why an ES module source failed to link: TypeScript, compiling one file at a time, keeps an import of a type that a
 * decorated signature names, and the module that declares it has no such export at run time.
 */
function typeImport(error: unknown): string {
  return error instanceof SyntaxError && error.message.includes('does not provide an export named')
    ? ". If that export is a type (an interface or type alias) that a decorated constructor or property names, import it with `import type`: compiled one file at a time, as Nest's own isolatedModules builds are, TypeScript can't tell it isn't a value"
    : ''
}

/** Loads the root module, composes it in preview mode with the repository's `@nestjs/core`, and reads its container. */
export async function composeApplication({
  root,
  core,
  moduleFile,
  moduleName,
  entry,
  include,
  format,
  loaded,
}: Application): Promise<Extraction> {
  const load = createRequire(path.join(core.directory, 'package.json'))
  const nest = load(core.directory) as NestCore
  const relative = slash(path.relative(root, moduleFile))
  let exported: unknown
  if (format.kind === 'module') {
    try {
      exported = await import(pathToFileURL(moduleFile).href)
    } catch (error) {
      throw new Error(
        `Cannot load the root module ${relative} as a native ES module (${format.reason}): ${describe(error)}${typeImport(error)}`,
        {
          cause: error,
        },
      )
    }
  } else {
    try {
      exported = createRequire(moduleFile)(moduleFile)
    } catch (error) {
      const unread = format.kind === 'unread' ? ` (${format.problem})` : ''
      // The application runs as CommonJS, so the ES module is a package it requires, or a source Node took for one.
      const esModule = esModuleFailure(error)
        ? `. ${relative} runs as CommonJS, and Node loaded an ES module it requires as one: requiring an ES module package needs Node.js 20.19, 22.12 or newer, and one with top-level await can't be required at all; see ${LIMITATIONS}`
        : ''
      throw new Error(`Cannot load the root module ${relative}: ${describe(error)}${unread}${esModule}`, {cause: error})
    }
  }
  const rootClass: unknown = typeof exported === 'object' && exported !== null ? Reflect.get(exported, moduleName) : undefined
  if (typeof rootClass !== 'function') {
    throw new TypeError(`${relative} does not export the module class ${moduleName}.`)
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
  // Importing a source already loaded returns its namespace without running it again; one that failed, which the
  // application caught (an optional import), exports nothing.
  const esModules = new Map<string, unknown>()
  for (const url of loaded) {
    try {
      esModules.set(fileURLToPath(url), await import(url))
    } catch {
      continue
    }
  }
  return compose({
    root,
    rootName: moduleName,
    entry,
    include,
    nestVersion: core.version,
    graph,
    modules: [...container.getModules().values()],
    coreProviders,
    esModules,
  })
}
