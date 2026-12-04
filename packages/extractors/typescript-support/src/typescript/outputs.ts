import path from 'node:path'
import {slash, type Project} from './model.js'

// Where a package's export targets come from when they are build output: the source a program's layout builds them
// from, or what `typesVersions` maps them to.

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value)

/** Whether an export target can be code: a script or declaration file, or a path or pattern without an extension. */
export const codeTarget = (target: string): boolean => !path.extname(target) || /\.[cm]?[jt]sx?$/u.test(target)

/** Extensions a source may have, for an output file or an extensionless path. */
const SOURCE_EXTENSIONS = ['.ts', '.tsx', '.mts', '.cts', '.js', '.jsx', '.mjs', '.cjs']
/** What the compiler writes, from a declaration file to a script: the extension a source's own replaces. */
const OUTPUT_EXTENSION = /(?:\.d)?\.[cm]?[jt]sx?$/u

/** Where a program writes its output (`outDir`, `declarationDir`) and the source directory it mirrors. */
export interface Layout {
  output: string
  source: string
}

/** The directory every path in `files` is in, as the compiler finds its common source directory. */
function commonDirectory(files: string[]): string | undefined {
  const [first, ...rest] = files.map(file => path.dirname(path.resolve(file)).split(path.sep))
  if (!first) return undefined
  let length = first.length
  for (const parts of rest) {
    let index = 0
    while (index < length && parts[index] === first[index]) index++
    length = index
  }
  return first.slice(0, length).join(path.sep) || path.sep
}

/** Each program's output directories, with the source directory (`rootDir`, else its sources' common one) each mirrors. */
export function layouts(project: Project): Layout[] {
  return project.programs.flatMap(program => {
    const options = program.getCompilerOptions()
    const source = options.rootDir ?? commonDirectory(program.getRootFileNames().filter(file => !/\.d\.[cm]?ts$/u.test(file)))
    if (source === undefined) return []
    return [options.declarationDir, options.outDir]
      .filter(output => output !== undefined)
      .map(output => ({output: path.resolve(output), source: path.resolve(source)}))
  })
}

/** The source files an output path (`dist/index.d.mts`) may have been built from, through the programs' layouts. */
export function sourcesOf(layout: Layout[], absolute: string): string[] {
  return layout.flatMap(({output, source}) => {
    const relative = path.relative(output, absolute)
    if (!relative || relative.startsWith('..') || path.isAbsolute(relative)) return []
    const base = path.join(source, relative).replace(OUTPUT_EXTENSION, '')
    return SOURCE_EXTENSIONS.map(extension => `${base}${extension}`)
  })
}

/**
 * What `typesVersions` maps a subpath to (`"*": ["src/*"]`), relative to the package. The root subpath is the
 * package's `types` (or `typings`) file, as the compiler maps it.
 */
export function typesVersionTargets(manifest: Record<string, unknown>, subpath: string): string[] {
  const versions = manifest.typesVersions
  if (!isRecord(versions)) return []
  const declared = manifest.types ?? manifest.typings
  const request = subpath === '.' ? (typeof declared === 'string' ? declared : 'index.d.ts').replace(/^\.\//u, '') : subpath.slice(2)
  const found: string[] = []
  for (const paths of Object.values(versions)) {
    if (!isRecord(paths)) continue
    for (const [pattern, mapped] of Object.entries(paths)) {
      if (!Array.isArray(mapped)) continue
      const [head = '', tail, ...more] = pattern.split('*')
      let star: string
      if (tail === undefined) {
        if (pattern !== request) continue
        star = ''
      } else if (more.length || request.length < head.length + tail.length || !request.startsWith(head) || !request.endsWith(tail)) {
        continue
      } else {
        star = request.slice(head.length, request.length - tail.length)
      }
      for (const target of mapped) if (typeof target === 'string') found.push(target.replaceAll('*', star))
    }
  }
  return found
}

/** The files a target may be: itself, its same-stem source or declarations, or, without an extension, a module's. */
export function alternatives(absolute: string): string[] {
  return [
    absolute,
    absolute
      .replace(/\.mjs$/u, '.mts')
      .replace(/\.cjs$/u, '.cts')
      .replace(/\.jsx?$/u, '.ts'),
    absolute.replace(/\.d\.([cm]?)ts$/u, '.$1ts'),
    absolute
      .replace(/\.mjs$/u, '.d.mts')
      .replace(/\.cjs$/u, '.d.cts')
      .replace(/\.js$/u, '.d.ts'),
    ...(path.extname(absolute)
      ? []
      : [...SOURCE_EXTENSIONS, '.d.ts'].flatMap(extension => [`${absolute}${extension}`, path.join(absolute, `index${extension}`)])),
  ]
}

/** Directories that conventionally hold build output, which a revision doesn't include unless it is committed. */
const BUILD_DIRECTORIES = new Set(['dist', 'build', 'out', 'lib'])

/** Whether a package's missing export target is build output: in a program's output directory, or a conventional one. */
export function isBuildOutput(layout: Layout[], directory: string, absolute: string): boolean {
  return (
    layout.some(({output}) => !path.relative(output, absolute).startsWith('..')) ||
    BUILD_DIRECTORIES.has(slash(path.relative(directory, absolute)).split('/')[0] ?? '')
  )
}
