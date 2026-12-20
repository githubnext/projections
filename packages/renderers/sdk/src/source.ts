// A renderer package's own `renderer.json`, its source: the manifest's fields, and where its output is, already there
// (`output`) or built by a command the team's toolchain runs (`build`) (`renderer-source/v0.json`).
import {maxCommandArguments, maxRendererSourcePathLength} from '@githubnext/projections-schemas'
import {parseRendererManifest, type RendererManifest} from './protocol/manifest.js'
import {keys, record} from './protocol/validation.js'

/** A command the team's own toolchain runs to build the renderer, and the directory it writes. */
export interface RendererSourceBuild {
  /** The argv the CLI runs in the package's directory, never through a shell, such as `["npm", "run", "build"]`. */
  command: string[]
  /** The directory the command writes, relative to the package. */
  output: string
}

/** A renderer package's source `renderer.json`: its manifest, and exactly one of `output` and `build`. */
export interface RendererSource extends RendererManifest {
  /** Output that's already there: a built directory, or a single HTML file (a raw HTML renderer). */
  output?: string
  /** A command the team's toolchain runs to build the renderer, and the directory it writes. */
  build?: RendererSourceBuild
}

/** The fields a source adds to the manifest; the build leaves them out of the manifest it writes. */
export const rendererSourceBuildFields = ['output', 'build'] as const

/** A path in the renderer's package: relative, `/`-separated, never leaving the package. */
function sourcePath(value: unknown): value is string {
  if (typeof value !== 'string' || !value || value.length > maxRendererSourcePathLength) return false
  if (value.startsWith('/') || /^[A-Za-z]:/u.test(value) || value.includes('\\')) return false
  return !value.split('/').includes('..')
}

/** An argv: 1 to `maxCommandArguments` strings without NUL, the first nonempty. */
function command(value: unknown): value is string[] {
  return (
    Array.isArray(value) &&
    value.length > 0 &&
    value.length <= maxCommandArguments &&
    value.every(argument => typeof argument === 'string' && !argument.includes('\0')) &&
    value[0] !== ''
  )
}

function parseBuild(value: unknown): RendererSourceBuild {
  if (!record(value) || !keys(value, ['command', 'output'])) {
    throw new Error('Renderer source build must be {"command": [...], "output": "<directory>"}')
  }
  if (!command(value.command)) {
    throw new Error(`Renderer source build.command must be an argv of 1-${maxCommandArguments} arguments, the first nonempty`)
  }
  if (!sourcePath(value.output)) throw new Error('Renderer source build.output must be a path inside the package')
  return {command: [...value.command], output: value.output}
}

/**
 * Validates a renderer package's source `renderer.json` strictly, as `renderer-source/v0.json` describes it.
 *
 * @throws `Error` naming the first problem: one of the manifest's (see `parseRendererManifest`), not exactly one of
 * `output` and `build`, a path that leaves the package, or a malformed `build`.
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
  if ((build.output === undefined) === (build.build === undefined)) {
    throw new Error('Renderer source needs exactly one of output (output that is already there) and build (a command that builds it)')
  }
  if (build.output !== undefined) {
    if (!sourcePath(build.output)) throw new Error('Renderer source output must be a path inside the package')
    return {...parsed, output: build.output}
  }
  return {...parsed, build: parseBuild(build.build)}
}
