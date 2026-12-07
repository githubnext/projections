// Which sources each configuration's program holds when entry points are named: the entry points it covers, its
// ambient declarations, and, apart, the entry points it checks without including them.
import path from 'node:path'
import ts from 'typescript'
import {superseded} from './bundles.js'

/** A program to build: the tsconfig it comes from, its roots, options and project references. */
export interface Configuration {
  /** The selected tsconfig it is, or a solution among them stands for it through references. */
  origin: string
  roots: string[]
  options: ts.CompilerOptions
  /** The projects it references, whose sources stand in for their unbuilt output. */
  references: readonly ts.ProjectReference[]
  /** Whether it is a solution: no files of its own, standing for the projects it references. */
  solution?: boolean
}

/** Whether a source declares globals other files use without importing it: a declaration file, or `declare global`. */
const ambient = (file: string, text: string | undefined): boolean => /\.d\.[cm]?ts$/u.test(file) || /\bdeclare\s+global\b/u.test(text ?? '')

/** The options of a program without a tsconfig. */
export const defaults = (): ts.CompilerOptions => ({
  target: ts.ScriptTarget.ES2022,
  module: ts.ModuleKind.ESNext,
  moduleResolution: ts.ModuleResolutionKind.Bundler,
  strict: true,
  allowJs: true,
  skipLibCheck: true,
  noEmit: true,
  types: [],
})

/**
 * With entry points, each configuration's roots are the entry points it covers,
 * so the program holds only what they reach: a tsconfig's tests and scripts,
 * whose dependencies may not be installed, are neither parsed nor checked. Its
 * ambient declarations (a `deno.d.ts`) stay, since what they declare is used
 * without an import. With `owners`, an entry point belongs to its own tsconfig
 * only, and one without (or outside what its tsconfig includes, unless `adopt`)
 * gets the default options; without, an entry point no configuration covers
 * takes the first one's. With `adopt`, a selected tsconfig checks the entry
 * points it owns even where its `include` leaves them out, as a package's
 * tsconfig may leave out its hand-written declarations. An entry point a
 * tsconfig checks without including it (a declaration bundle, hand-written
 * declarations) is a program of its own, with the tsconfig's options and none
 * of its sources: they may declare what it declares again, as the sources a
 * bundle is built from do (TS6200), and they are no part of its API.
 */
export function scopeToEntries(
  result: Configuration[],
  entries: string[],
  texts: Map<string, string>,
  owners?: Map<string, string>,
  adopt = false,
): void {
  const covered = new Set<string>()
  // A solution and the projects it references share their origin: an entry point no project of its owner includes is
  // adopted by the first of them that isn't the solution, which stands only for its references.
  const rootSets = new Map(result.map(configuration => [configuration, new Set(configuration.roots.map(root => path.resolve(root)))]))
  const includes = (configuration: Configuration, file: string): boolean => rootSets.get(configuration)?.has(file) ?? false
  const adopters = new Map<string, Configuration>()
  for (const configuration of result) {
    if (!configuration.solution && !adopters.has(configuration.origin)) adopters.set(configuration.origin, configuration)
  }
  const included = new Set(entries.filter(file => result.some(item => item.origin === owners?.get(file) && includes(item, file))))
  // Programs of the entry points a tsconfig checks without including them, each with its options alone.
  const separate: Configuration[] = []
  for (const configuration of result) {
    const files = rootSets.get(configuration) ?? new Set<string>()
    const owned = (file: string): boolean => owners?.get(file) === configuration.origin
    const own = entries.filter(file => files.has(file) && (!owners || owned(file)))
    const adopted = adopt
      ? entries.filter(
          file => owned(file) && !files.has(file) && !included.has(file) && adopters.get(configuration.origin) === configuration,
        )
      : []
    configuration.roots = own.length ? [...own, ...[...files].filter(file => !own.includes(file) && ambient(file, texts.get(file)))] : []
    for (const file of [...own, ...adopted]) covered.add(file)
    if (adopted.length) separate.push({...configuration, roots: adopted, solution: false})
  }
  const uncovered = entries.filter(file => !covered.has(file))
  const [first] = result
  if (uncovered.length && (!first || (owners && !adopt))) {
    result.push({origin: '', roots: uncovered, options: defaults(), references: []})
  } else if (uncovered.length && first) {
    separate.push({...first, roots: uncovered, solution: false})
  }
  result.push(...separate)
  // A bundle of declarations (dts-buddy's) stands for the ambient sources it is built from (`superseded`).
  const entrySet = new Set(entries)
  for (const configuration of result) {
    const left = superseded(configuration.roots, entrySet, texts)
    if (left.size) configuration.roots = configuration.roots.filter(file => !left.has(file))
  }
}
