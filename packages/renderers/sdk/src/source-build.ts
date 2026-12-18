// Building a renderer from its source `renderer.json` with Vite: reading it, and the build options it declares.
import type {UserConfig} from 'vite'
import {packagePath, readSourceFile} from '../build/source.mjs'
import type {RendererBuildOptions} from './vite.js'
import {parseRendererSource, type RendererJsx, type RendererSource} from './source.js'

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

/**
 * The build options a renderer source read from `file` declares. Its paths are relative to its own directory; the
 * options' are absolute.
 */
export function rendererSourceOptions(source: RendererSource, file: string, outDir?: string): RendererBuildOptions {
  const directory = sourceDirectory(file)
  const path = (inPackage: string) => packagePath(directory, inPackage)
  const {changeHighlighting, ...capabilities} = source.capabilities ?? {}
  return {
    ...moduleOption(source, path),
    name: source.name,
    title: source.title,
    handles: source.handles,
    ...(source.comparisonModes ? {comparisonModes: source.comparisonModes} : {}),
    ...(source.accepts ? {accepts: source.accepts} : {}),
    ...(source.nouns ? {nouns: source.nouns} : {}),
    ...(source.nests ? {nests: source.nests} : {}),
    ...(changeHighlighting ? {changeHighlighting} : {}),
    ...(Object.keys(capabilities).length ? {capabilities} : {}),
    ...(source.jsx ? {jsx: source.jsx} : {}),
    ...(source.styles ? {styles: source.styles.map(path)} : {}),
    ...(outDir === undefined ? {} : {outDir}),
  }
}

/** The source's `view` or `entry`, at `path`. */
function moduleOption(source: RendererSource, path: (inPackage: string) => string): {view: string} | {entry: string} {
  if (source.view) return {view: path(source.view)}
  if (source.entry) return {entry: path(source.entry)}
  throw new Error('A renderer source names a view or an entry')
}

/** Vite's esbuild options for `jsx`: the automatic runtime of a package, or a classic factory. */
export function esbuildJsx(jsx: RendererJsx): NonNullable<UserConfig['esbuild']> {
  if ('importSource' in jsx) return {jsx: 'automatic', jsxImportSource: jsx.importSource}
  return {jsx: 'transform', jsxFactory: jsx.factory, ...(jsx.fragment ? {jsxFragment: jsx.fragment} : {})}
}

/** A renderer build declared as data: the package's source `renderer.json` (see `RendererSource`). */
export interface RendererSourceBuildOptions {
  /** The source `renderer.json`, relative to the current directory (default `renderer.json`). */
  source?: string
  /** Output directory (default `dist`). */
  outDir?: string
}

/** Imports of `styles` (absolute or root-relative paths), one per line. */
export function styleImports(styles: readonly string[] | undefined): string {
  return (styles ?? []).map(style => `import ${JSON.stringify(style)}\n`).join('')
}
