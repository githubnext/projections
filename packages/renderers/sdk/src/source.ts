// A renderer package's own `renderer.json`, its source: the manifest its build writes, plus how to build it, as data,
// so a build runs none of the package's code (`renderer-source/v0.json`).
import {
  maxJsxNameLength,
  maxPackageNameLength,
  maxRendererSourcePathLength,
  maxRendererStyles,
  rendererCapabilityFlags,
  rendererRuntimes,
  type RendererRuntime,
} from '@githubnext/projections-schemas'
import {parseCapabilities} from './protocol/capabilities.js'
import {parseRendererManifest, type RendererManifest} from './protocol/manifest.js'
import type {RendererCapabilities} from './protocol/messages.js'
import {keys, record} from './protocol/validation.js'

/**
 * How a renderer's JSX compiles: `importSource`, the package whose automatic JSX runtime it uses (`react`, `preact`,
 * …), or `factory` and an optional `fragment`, the functions classic JSX calls (`h`, `Fragment`).
 */
export type RendererJsx = {importSource: string} | {factory: string; fragment?: string}

/** The capabilities a source declares for its view's generated entry: `changeHighlighting` (default `supported`), `pace` and the flags. */
export type RendererSourceCapabilities = Partial<Omit<RendererCapabilities, 'comparisonModes' | 'controls'>>

/** A renderer package's source `renderer.json`: its manifest and its build, declared as data. */
export interface RendererSource extends RendererManifest {
  /** The shared runtime the host supplies: `react`, `sdk` or `none`. */
  runtime: RendererRuntime
  /** A module exporting the renderer's React component as `View`, mounted with the kit; only with `runtime: "react"`. */
  view?: string
  /** The module that starts the renderer itself, in any framework or none. */
  entry?: string
  /** How to compile JSX; absent, the build reads `tsconfig.json`. */
  jsx?: RendererJsx
  /** Plain CSS stylesheets to include besides those its modules import. */
  styles?: string[]
  /** The capabilities the generated entry declares for a `view`. */
  capabilities?: RendererSourceCapabilities
}

/** The fields a source adds to the manifest; the build leaves them out of the manifest it writes. */
export const rendererSourceBuildFields = ['runtime', 'view', 'entry', 'jsx', 'styles', 'capabilities'] as const

/** A path in the renderer's package: relative, `/`-separated, never leaving the package. */
function sourcePath(value: unknown): value is string {
  if (typeof value !== 'string' || !value || value.length > maxRendererSourcePathLength) return false
  if (value.startsWith('/') || /^[A-Za-z]:/u.test(value) || value.includes('\\')) return false
  return !value.split('/').includes('..')
}

/** A JSX factory or fragment name. */
function jsxName(part: unknown): part is string {
  return typeof part === 'string' && part.length > 0 && part.length <= maxJsxNameLength
}

/** One of `rendererRuntimes`. */
function isRuntime(value: unknown): value is RendererRuntime {
  return rendererRuntimes.some(runtime => runtime === value)
}

function parseJsx(value: unknown): RendererJsx {
  const problem = 'Renderer source jsx must be {"importSource": "<package>"} or {"factory": "<name>", "fragment"?: "<name>"}'
  if (!record(value)) throw new Error(problem)
  if ('importSource' in value) {
    if (!keys(value, ['importSource']) || typeof value.importSource !== 'string') throw new Error(problem)
    if (!value.importSource || value.importSource.length > maxPackageNameLength) throw new Error(problem)
    return {importSource: value.importSource}
  }
  if (!keys(value, ['factory', 'fragment'])) throw new Error(problem)
  const {factory, fragment} = value
  if (!jsxName(factory) || (fragment !== undefined && !jsxName(fragment))) throw new Error(problem)
  return {factory, ...(fragment === undefined ? {} : {fragment})}
}

function parseStyles(value: unknown): string[] {
  if (!Array.isArray(value) || !value.length || value.length > maxRendererStyles || !value.every(sourcePath)) {
    throw new Error(`Renderer source styles must be 1-${maxRendererStyles} stylesheet paths inside the package`)
  }
  if (new Set(value).size !== value.length) throw new Error('Renderer source styles must be distinct')
  return [...value]
}

function parseSourceCapabilities(value: unknown): RendererSourceCapabilities {
  const problem = `Renderer source capabilities may declare changeHighlighting, pace and the flags ${rendererCapabilityFlags.join(', ')}`
  if (!record(value) || !keys(value, ['changeHighlighting', 'pace', ...rendererCapabilityFlags])) throw new Error(problem)
  const {changeHighlighting = 'supported', ...rest} = value
  const parsed = parseCapabilities({changeHighlighting, ...rest})
  if (!parsed) throw new Error(problem)
  return parsed
}

/**
 * Validates a renderer package's source `renderer.json` strictly, as `renderer-source/v0.json` describes it.
 *
 * @throws `Error` naming the first problem: one of the manifest's (see `parseRendererManifest`), an unknown
 * `runtime`, not exactly one of `view` and `entry`, a `view` without `runtime: "react"`, a path that leaves the
 * package, or a malformed `jsx`, `styles` or `capabilities`.
 */
export function parseRendererSource(value: unknown): RendererSource {
  if (!record(value)) throw new Error('Unsupported renderer manifest')
  // `Object.fromEntries` defines each field as its own, so a `__proto__` key stays a field the manifest's check rejects
  // as unknown, rather than setting the prototype.
  const fields = Object.entries(value)
  const isBuild = ([name]: [string, unknown]) => (rendererSourceBuildFields as readonly string[]).includes(name)
  const build = Object.fromEntries(fields.filter(isBuild))
  const manifest = Object.fromEntries(fields.filter(field => !isBuild(field)))
  const parsed = parseRendererManifest(manifest)
  const runtime = build.runtime
  if (!isRuntime(runtime)) {
    throw new Error(`Renderer source runtime must be one of ${rendererRuntimes.map(name => `"${name}"`).join(', ')}`)
  }
  if ((build.view === undefined) === (build.entry === undefined)) {
    throw new Error('Renderer source needs exactly one of view (a React View the kit mounts) and entry (a module that connects itself)')
  }
  if (build.view !== undefined && runtime !== 'react') {
    throw new Error('Renderer source view mounts a React View, so it needs runtime "react"; use entry for another runtime')
  }
  const path = build.view ?? build.entry
  if (!sourcePath(path)) throw new Error(`Renderer source ${build.view === undefined ? 'entry' : 'view'} must be a path inside the package`)
  if (build.capabilities !== undefined && build.view === undefined) {
    throw new Error(
      'Renderer source capabilities configure the entry the build generates for a view; an entry declares its own when it connects',
    )
  }
  return {
    ...parsed,
    runtime,
    ...(build.view === undefined ? {entry: path} : {view: path}),
    ...(build.jsx === undefined ? {} : {jsx: parseJsx(build.jsx)}),
    ...(build.styles === undefined ? {} : {styles: parseStyles(build.styles)}),
    ...(build.capabilities === undefined ? {} : {capabilities: parseSourceCapabilities(build.capabilities)}),
  }
}
