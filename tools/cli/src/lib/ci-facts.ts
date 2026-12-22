// What the CI plan (ci-plan.ts) reads from the repository rather than keeping its own lists: the workspace and crate
// graph, the browser suites and what their scripts build, the renderers the harness tests, the crates coverage and
// mutation testing examine, and the generator registry.
import {existsSync, readdirSync} from 'node:fs'
import {join, posix} from 'node:path'
import {withBuildDependencies} from './ci-builds.ts'
import {guardedModules} from './ci-guards.ts'
import {generators, type Generator} from './generated.ts'
import {findUnit, hasScripts, loadUnits, ownerOf, type Unit} from './packages.ts'
import {git, readJson, readText} from './repo.ts'
import {arrayOf, firstGroups, isString, optional, shape} from './guards.ts'

export interface BrowserSuite {
  /** The workspace with a `test:browser` script. */
  path: string
  /**
   * Workspaces its `test:browser` script builds first (`--workspace <name>`), such as the Storybook, and those under
   * its Playwright `testDir` when that is outside it (the renderer harness runs every renderer's specs).
   */
  uses: string[]
}

export interface RepoFacts {
  /** The workspaces and crates, with the build dependencies their manifests don't declare (ci-builds.ts). */
  units: Unit[]
  browserSuites: BrowserSuite[]
  /** packages/renderers/<name> directories with a scenarios.json: the renderers the harness runs. */
  harnessRenderers: string[]
  /** The examine_globs and exclude_globs of the cargo-mutants configurations (.cargo/mutants*.toml). */
  mutants: {examine: string[]; exclude: string[]}
  /** The crates whose coverage gates (.cargo/coverage.json) run when a change reaches them: those without `watch`. */
  coverage: string[]
  /** The files whose change runs a coverage gate: the `watch` globs of .cargo/coverage.json. */
  coverageWatch: string[]
  generators: Generator[]
  /**
   * Files and directories read by path that the manifests don't declare: what crates read at build or test time
   * besides their sources, and the extractions and comparators renderers' scenarios.json files name.
   */
  fileInputs: FileInput[]
  /** Globs of the Rust module files an OS guard covers from outside them (`#[cfg(unix)] mod unix;`): ci-guards.ts. */
  osModules: string[]
}

export interface FileInput {
  /** The crate or workspace that reads it. */
  reader: string
  path: string
  /** Read only by its tests (`tests/`, `benches/`): the crate's own suites need running, its dependants don't change. */
  test: boolean
}

/** `.cargo/coverage.json`: each gate's packages, and the files a watching gate covers instead. */
const isCoverageConfig = shape({gates: arrayOf(shape({packages: arrayOf(isString), watch: optional(arrayOf(isString))}))})

/** The workspaces a script names with `--workspace <name>`. */
function workspacesNamed(units: readonly Unit[], script: string): string[] {
  const names = firstGroups(script, /--workspace[= ](\S+)/gu)
  return names.flatMap(name => findUnit(units, name)?.path ?? [])
}

/** The strings of a TOML array (`key = [...]`), skipping comment lines. */
export function tomlStrings(text: string, key: string): string[] {
  const start = new RegExp(`^${key}\\s*=\\s*\\[`, 'm').exec(text)
  if (!start) return []
  // Strings, comments and the closing bracket, in order: the array ends at the first `]` outside a string.
  const tokens = text.slice(start.index + start[0].length).matchAll(/"([^"]*)"|'([^']*)'|#[^\n]*|\]/gu)
  const strings: string[] = []
  for (const [token, double, single] of tokens) {
    if (token === ']') break
    // A comment captures neither; a string captures one of the two.
    const string = double ?? single
    if (string !== undefined) strings.push(string)
  }
  return strings
}

const includes = [
  // include_str!("../x.json") and include_bytes!, relative to the source file.
  {pattern: /include_(?:str|bytes)!\(\s*"([^"]+)"\s*\)/gu, fromCrate: false},
  // concat!(env!("CARGO_MANIFEST_DIR"), "/../x") and Path::new(env!("CARGO_MANIFEST_DIR")).join("../x"), relative to the crate.
  {pattern: /env!\("CARGO_MANIFEST_DIR"\)\s*,\s*"\/?([^"]+)"/gu, fromCrate: true},
  {pattern: /env!\("CARGO_MANIFEST_DIR"\)\)\.join\("([^"]+)"\)/gu, fromCrate: true},
]

/** What each crate's Rust sources read by path. The repository root and the crate's ancestors are left out: too broad. */
export function crateFileInputs(root: string, units: readonly Unit[]): FileInput[] {
  const found = new Map<string, FileInput>()
  for (const file of (git(root, ['ls-files', '*.rs']) ?? '').split('\n').filter(Boolean)) {
    const crate = ownerOf(units, file)
    if (!crate?.kinds.includes('crate')) continue
    const text = readText(root, file) ?? ''
    for (const {pattern, fromCrate} of includes) {
      for (const named of firstGroups(text, pattern)) {
        const path = posix.normalize(posix.join(fromCrate ? crate.path : posix.dirname(file), named)).replace(/\/$/u, '')
        if (path.startsWith('..') || path === '.' || crate.path === path || crate.path.startsWith(`${path}/`)) continue
        const test = /^(?:tests|benches)\//u.test(posix.relative(crate.path, file))
        const key = `${crate.path} ${path}`
        found.set(key, {reader: crate.path, path, test: test && (found.get(key)?.test ?? true)})
      }
    }
  }
  return [...found.values()].toSorted((a, b) => a.reader.localeCompare(b.reader) || a.path.localeCompare(b.path))
}

/** The files a renderer's scenarios.json names outside its package: extractions and comparators its stories show. */
export function scenarioInputs(root: string, renderers: readonly string[]): FileInput[] {
  return renderers.flatMap(name => {
    const reader = `packages/renderers/${name}`
    const text = readText(root, `${reader}/scenarios.json`) ?? ''
    const paths = firstGroups(text, /"(\.\.\/[^"]+)"/gu).map(path => posix.normalize(posix.join(reader, path)))
    return [...new Set(paths)].filter(path => !path.startsWith('..')).map(path => ({reader, path, test: false}))
  })
}

/** The workspaces under a suite's Playwright `testDir`, when that is outside the suite. */
function underTestDir(root: string, units: readonly Unit[], suite: string): string[] {
  const testDir = /testDir:\s*'([^']+)'/u.exec(readText(root, `${suite}/playwright.config.ts`) ?? '')?.[1]
  if (!testDir) return []
  const directory = posix.normalize(posix.join(suite, testDir))
  if (directory === suite || directory.startsWith(`${suite}/`)) return []
  return units.map(unit => unit.path).filter(path => path !== suite && path.startsWith(`${directory}/`))
}

/**
 * What reads `path`, and whether only in tests. Generated files are committed and checked, so a change that alters a
 * generator's output includes the output, which is what its readers read.
 */
export function readersOf(facts: Pick<RepoFacts, 'fileInputs'>, path: string): {build: string[]; test: string[]} {
  const reads = (input: string) => path === input || path.startsWith(`${input}/`)
  const readers = facts.fileInputs.filter(input => reads(input.path))
  const build = [...new Set(readers.filter(input => !input.test).map(input => input.reader))].toSorted()
  const test = [...new Set(readers.filter(input => input.test).map(input => input.reader))]
    .filter(reader => !build.includes(reader))
    .toSorted()
  return {build, test}
}

/** The Rust module files OS guards cover from the files that declare them (ci-guards.ts's guardedModules). */
function osModules(root: string): string[] {
  const declaring =
    git(root, [
      'grep',
      '-lE',
      String.raw`^[[:space:]]*(pub(\([^)]*\))?[[:space:]]+)?mod[[:space:]]+[A-Za-z0-9_]+[[:space:]]*;`,
      '--',
      '*.rs',
    ]) ?? ''
  return declaring
    .split('\n')
    .filter(Boolean)
    .flatMap(path => guardedModules(path, readText(root, path) ?? ''))
    .toSorted()
}

export function repoFacts(root: string): RepoFacts {
  const units = withBuildDependencies(root, loadUnits(root))
  const script = (path: string, name: string) => readJson(root, `${path}/package.json`, hasScripts)?.scripts?.[name] ?? ''
  const renderers = join(root, 'packages/renderers')
  const harnessRenderers = readdirSync(renderers, {withFileTypes: true})
    .filter(entry => entry.isDirectory() && existsSync(join(renderers, entry.name, 'scenarios.json')))
    .map(entry => entry.name)
    .toSorted()
  const mutants = readdirSync(join(root, '.cargo'))
    .filter(name => /^mutants.*\.toml$/u.test(name))
    .toSorted()
    .map(name => readText(root, `.cargo/${name}`) ?? '')
  const gates = readJson(root, '.cargo/coverage.json', isCoverageConfig)?.gates ?? []
  const coverage = gates.filter(gate => !gate.watch).flatMap(gate => gate.packages.flatMap(name => findUnit(units, name)?.path ?? []))
  return {
    units,
    browserSuites: units
      .filter(unit => unit.scripts.includes('test:browser'))
      .map(unit => ({
        path: unit.path,
        uses: [...workspacesNamed(units, script(unit.path, 'test:browser')), ...underTestDir(root, units, unit.path)],
      })),
    harnessRenderers,
    mutants: {
      examine: mutants.flatMap(text => tomlStrings(text, 'examine_globs')),
      exclude: mutants.flatMap(text => tomlStrings(text, 'exclude_globs')),
    },
    coverage,
    coverageWatch: gates.flatMap(gate => gate.watch ?? []),
    generators,
    fileInputs: [...crateFileInputs(root, units), ...scenarioInputs(root, harnessRenderers)],
    osModules: osModules(root),
  }
}
