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

/** Why Node runs `file` as a native ES module: an `.mts` file, or one in a package whose `package.json` sets `"type": "module"`. */
function nativeModule(root: string, file: string): string | undefined {
  if (file.endsWith('.mts')) return 'it is an .mts file'
  const manifest = nearest(root, path.dirname(file), 'package.json')
  if (!manifest) return undefined
  try {
    const type = (JSON.parse(withoutBom(readFileSync(manifest, 'utf8'))) as {type?: unknown}).type
    return type === 'module' ? `${slash(path.relative(root, manifest))} sets "type": "module"` : undefined
  } catch {
    return undefined
  }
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
    const esm = nativeModule(root, moduleFile)
    if (esm) {
      throw new Error(
        `nestjs-di cannot load ${relative}: ${esm}, so Node runs it as a native ES module, and nestjs-di loads applications only as CommonJS (${describe(error)}). ` +
          `Native ES module applications are not supported; see ${LIMITATIONS}`,
        {cause: error},
      )
    }
    throw new Error(`Cannot load the root module ${relative}: ${describe(error)}`, {cause: error})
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
