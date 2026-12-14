import path from 'node:path'
import {slash, type Project} from './model.js'
import {rules} from './rules.js'

// Where a package's export targets come from when they are build output: the source a program's layout builds them
// from.

/** What the compiler writes, from a declaration file to a script: the extension a source's own replaces. */
const OUTPUT_EXTENSION = /(?:\.d)?\.[cm]?[jt]sx?$/u

/** The source extensions an ES module's (`m`) or a CommonJS module's (`c`) output may come from, its own first. */
const sourcesByFlavor = new Map([
  ['m', ['.mts', '.ts', '.tsx', '.cts']],
  ['c', ['.cts', '.ts', '.tsx', '.mts']],
])

/** The extensions of the sources an output file may come from, the one whose output it is first (`.mts` for `.d.mts`). */
function sourceExtensions(output: string): string[] {
  const flavor = /\.(?:d\.)?([cm]?)[jt]sx?$/u.exec(output)?.[1] ?? ''
  const typed = sourcesByFlavor.get(flavor) ?? ['.ts', '.tsx', '.mts', '.cts']
  return [...typed, ...typed.map(extension => extension.replace('t', 'j'))]
}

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

/**
 * Each program's output directories, with the source directory each mirrors: `rootDir`, else, as the compiler
 * finds it, the common directory of the files it would emit (its sources, not declaration files, installed packages
 * or the referenced projects whose sources stand in for their output).
 */
export function layouts(project: Project): Layout[] {
  return project.programs.flatMap(program => {
    const options = program.getCompilerOptions()
    const referenced = new Set(
      (program.getResolvedProjectReferences() ?? [])
        .flatMap(reference => reference?.commandLine.fileNames ?? [])
        .map(file => path.resolve(file)),
    )
    const emitted = program
      .getSourceFiles()
      .map(source => path.resolve(source.fileName))
      .filter(file => !/\.d\.[cm]?ts$/u.test(file) && !file.split(path.sep).includes('node_modules') && !referenced.has(file))
    const source = options.rootDir ?? commonDirectory(emitted)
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
    return sourceExtensions(absolute).map(extension => `${base}${extension}`)
  })
}

/** The patterns a wildcard output target (`dist/*.js`) may stand for: same-stem sources, then sources the layouts build it from. */
export function patternSources(layout: Layout[], absolute: string): string[] {
  if (!OUTPUT_EXTENSION.test(absolute)) return []
  const base = absolute.replace(OUTPUT_EXTENSION, '')
  return [...sourceExtensions(absolute).map(extension => `${base}${extension}`), ...sourcesOf(layout, absolute)]
}

/**
 * The files a target may be, in the order they are tried: itself, then each of `rules.json`'s rewrites of its suffix
 * (its same-stem source, a declaration's source, its declarations), then, without an extension, a module's files.
 */
export function alternatives(absolute: string): string[] {
  const {rewrites, extensionless, index} = rules.alternatives
  const rewritten = rewrites.map(rewrite => {
    for (const [suffix = '', replacement = ''] of rewrite) {
      if (suffix && absolute.endsWith(suffix)) return `${absolute.slice(0, -suffix.length)}${replacement}`
    }
    return absolute
  })
  const modules = path.extname(absolute)
    ? []
    : extensionless.flatMap(extension => [`${absolute}${extension}`, path.join(absolute, `${index}${extension}`)])
  return [absolute, ...rewritten, ...modules]
}

/** Directories that conventionally hold build output, which a revision doesn't include unless it is committed. */
const BUILD_DIRECTORIES = new Set(rules.buildDirectories)

/** Whether a package's missing export target is build output: in a program's output directory, or a conventional one. */
export function isBuildOutput(layout: Layout[], directory: string, absolute: string): boolean {
  return (
    layout.some(({output}) => !path.relative(output, absolute).startsWith('..')) ||
    BUILD_DIRECTORIES.has(slash(path.relative(directory, absolute)).split('/')[0] ?? '')
  )
}
