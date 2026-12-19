/*
 * A custom renderer's build, as the extension asks the backend for it so a saved source reaches the projection's tabs
 * without a separate `npm run watch`: which package builds it, which saved files are its sources, and how the
 * Definition view's Renderer row says the build's state. The backend runs the build and reads its output
 * (packages/cli/src/renderer_builds/). Nothing here imports VS Code (or anything at run time).
 */
import type {Definition} from './projections/definitions.js'

const relative = (path: unknown): string | undefined =>
  typeof path === 'string' && path && !path.startsWith('/') && !path.split(/[\\/]/u).includes('..')
    ? path.replace(/^\.\//u, '').replace(/\/+$/u, '')
    : undefined

/**
 * The renderer package a custom renderer is built from, repository-relative: its `source` (whose `renderer.json` says
 * how it builds, as `projections init --renderer custom` scaffolds it), or a bundle's directory's parent when the
 * bundle is a `dist` directory (as the CLI finds a renderer's development server). The caller checks it has a
 * `package.json`.
 */
export function rendererPackage(definition: Definition): string | undefined {
  const renderer = definition.renderer as unknown
  if (typeof renderer !== 'object' || renderer === null) return undefined
  const source = (renderer as {source?: unknown}).source
  if (typeof source === 'string') {
    const path = relative(source)
    if (path) return path
    return source === '.' || source === './' ? '.' : undefined
  }
  const bundle = relative((renderer as {bundle?: unknown}).bundle)
  if (!bundle) return undefined
  const parts = bundle.split('/')
  if (parts.at(-1) !== 'dist') return undefined
  return parts.slice(0, -1).join('/') || '.'
}

/**
 * The renderer's sources, repository-relative: its declared `sources`, else its package (less its output, which the
 * backend's scan leaves out) for a renderer by its package, or its package's `src` for a bundle.
 */
export function rendererSources(definition: Definition): string[] {
  const renderer = definition.renderer as unknown
  if (typeof renderer !== 'object' || renderer === null) return []
  const declared = (renderer as {sources?: unknown}).sources
  const sources = Array.isArray(declared) ? declared.map(relative).filter((path): path is string => Boolean(path)) : []
  if (sources.length) return sources
  const pkg = rendererPackage(definition)
  if (!pkg) return []
  if (typeof (renderer as {source?: unknown}).source === 'string') return [pkg]
  return [pkg === '.' ? 'src' : `${pkg}/src`]
}

/** A file's path inside a package directory (`.` holds every file), or undefined when it is outside it. */
function insidePackage(file: string, pkg: string): string | undefined {
  if (pkg === '.') return file
  return file.startsWith(`${pkg}/`) ? file.slice(pkg.length + 1) : undefined
}

/**
 * Whether a saved file (repository-relative) is one of the renderer's sources: a declared source or under one, never
 * its bundle, dependencies or build output.
 */
export function isRendererSource(definition: Definition, path: string): boolean {
  const file = relative(path)
  if (!file) return false
  const pkg = rendererPackage(definition)
  if (pkg) {
    const inside = insidePackage(file, pkg)
    if (inside !== undefined && /^(?:dist|node_modules)(?:\/|$)/u.test(inside)) return false
  }
  return rendererSources(definition).some(source => source === '.' || file === source || file.startsWith(`${source}/`))
}

/** A renderer build's state: `untrusted` (the workspace isn't, so nothing runs), then building, built or failed. */
export type BuildPhase = 'untrusted' | 'building' | 'built' | 'failed'

export interface BuildState {
  phase: BuildPhase
  /** Why it failed: the build's first error line, or why it couldn't start. */
  error?: string
  /** The script it runs (`npm run watch`). */
  script?: string
  /** The renderer package, repository-relative. */
  package?: string
  /** The error names its file and position (esbuild's `file:line:column: ERROR:`). */
  located?: boolean
}

/** The Definition view's Renderer row: its description's suffix, its icon while it builds, and its tooltip's lines. */
export function buildRow(state: BuildState): {description: string; icon?: string; detail: string} {
  const script = state.script ? `\`npm run ${state.script}\`` : 'its build'
  const where = state.package ? ` in \`${state.package}\`` : ''
  switch (state.phase) {
    case 'untrusted':
      return {
        description: 'needs trust',
        detail: `Saving its sources would rebuild it (${script}${where}), which runs repository code: trust the workspace to allow it.`,
      }
    case 'building':
      return {description: 'building', icon: 'loading~spin', detail: `Building (${script}${where}, a task in the terminal).`}
    case 'built':
      return {description: 'built', detail: `Built (${script}${where}). Tabs reload the renderer when its bundle changes.`}
    case 'failed':
      return {
        description: 'build failed',
        icon: 'error',
        detail: [
          `The build failed (${script}${where}):`,
          '',
          `    ${state.error ?? 'see its task terminal'}`,
          '',
          'Problems lists its errors.',
        ].join('\n'),
      }
  }
  throw new TypeError('Unknown build phase')
}
