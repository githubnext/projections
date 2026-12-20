// Building a renderer with Vite from its package's source `renderer.json`: reading it, and the build options it gives.
import type {UserConfig} from 'vite'
import {packagePath, readSourceFile} from '../build/source.mjs'
import type {RendererBuildOptions, RendererJsx} from './vite.js'
import {parseRendererSource, type RendererSource} from './source.js'

/** What went wrong, in words. */
function message(error: unknown): string {
  return error instanceof Error ? error.message : String(error)
}

/** The directory a source file is in, absolute. */
function sourceDirectory(file: string): string {
  return packagePath(file, '..')
}

/** Where `rendererConfig()` reads a renderer's source when given none: the package's own `renderer.json`. */
export const defaultRendererSource = 'renderer.json'

/**
 * Reads and validates the renderer source at `file` (relative to the current directory; see `parseRendererSource`).
 *
 * @throws `Error` naming the file and its first problem.
 */
export function readRendererSource(file: string): RendererSource {
  let value: unknown
  try {
    value = readSourceFile(file)
  } catch (error) {
    throw new Error(`Cannot read the renderer source ${file}: ${message(error)}`, {cause: error})
  }
  try {
    return parseRendererSource(value)
  } catch (error) {
    throw new Error(`${file}: ${message(error)}`, {cause: error})
  }
}

/** The manifest's fields, which a source build reads from the package's `renderer.json` rather than from code. */
type ManifestOptions = 'name' | 'title' | 'handles' | 'comparisonModes' | 'accepts' | 'nouns' | 'nests'

/**
 * A renderer build whose manifest comes from the package's source `renderer.json` (see `RendererSource`), and whose
 * view or entry, JSX settings, stylesheets and capabilities come from code, in the team's Vite config, where its dev
 * server reads them too.
 */
export type RendererSourceBuildOptions = Omit<RendererBuildOptions, ManifestOptions | 'outDir'> & {
  /** The source `renderer.json`, relative to the current directory (default `renderer.json`). */
  source?: string
  /** Output directory; default the source's `build.output`, else its `output` when that's a directory, else `dist`. */
  outDir?: string
}

/**
 * Where a source's build writes by default: its `build.output`, always a directory, or its `output` unless that's a
 * single HTML file.
 */
function sourceOutDir(source: RendererSource, directory: string): string | undefined {
  if (source.build) return packagePath(directory, source.build.output)
  if (source.output === undefined || /\.html?$/iu.test(source.output)) return undefined
  return packagePath(directory, source.output)
}

/**
 * The build options for the renderer source read from `file`: its manifest's fields, with `options` (the view or
 * entry, and the rest of the build) from code.
 */
export function rendererSourceOptions(
  source: RendererSource,
  file: string,
  options: Omit<RendererSourceBuildOptions, 'source'> = {},
): RendererBuildOptions {
  const {outDir, ...build} = options
  const output = outDir ?? sourceOutDir(source, sourceDirectory(file))
  return {
    ...build,
    name: source.name,
    title: source.title,
    handles: source.handles,
    ...(source.comparisonModes ? {comparisonModes: source.comparisonModes} : {}),
    ...(source.accepts ? {accepts: source.accepts} : {}),
    ...(source.nouns ? {nouns: source.nouns} : {}),
    ...(source.nests ? {nests: source.nests} : {}),
    ...(output === undefined ? {} : {outDir: output}),
  }
}

/** Vite's esbuild options for `jsx`: the automatic runtime of a package, or a classic factory. */
export function esbuildJsx(jsx: RendererJsx): NonNullable<UserConfig['esbuild']> {
  if ('importSource' in jsx) return {jsx: 'automatic', jsxImportSource: jsx.importSource}
  return {jsx: 'transform', jsxFactory: jsx.factory, ...(jsx.fragment ? {jsxFragment: jsx.fragment} : {})}
}

/** Imports of `styles` (absolute or root-relative paths), one per line. */
export function styleImports(styles: readonly string[] | undefined): string {
  return (styles ?? []).map(style => `import ${JSON.stringify(style)}\n`).join('')
}
