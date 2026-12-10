// `tools test --coverage`: line, branch and function coverage of a workspace's Node tests. Every Node process the tests
// start records V8's own block coverage (NODE_V8_COVERAGE names where); this merges what the processes recorded, maps it
// back to the workspace's src/ through the source maps its builds write, counts the source files no test loaded as
// uncovered, and writes istanbul's lcov and HTML reports under coverage/ (git ignores it). A line counts only when
// the build emitted code for it: blank lines, comments, types and imports of types are neither covered nor uncovered.
import {mergeProcessCovs, type ProcessCov} from '@bcoe/v8-coverage'
import {eachMapping, encodedMap, TraceMap} from '@jridgewell/trace-mapping'
import libCoverage from 'istanbul-lib-coverage'
import libReport from 'istanbul-lib-report'
import reports from 'istanbul-reports'
import ts from 'typescript'
import v8ToIstanbul from 'v8-to-istanbul'
import {existsSync, mkdirSync, readdirSync, readFileSync, realpathSync, rmSync, writeFileSync} from 'node:fs'
import type {Profiler} from 'node:inspector'
import {basename, dirname, extname, join, relative, resolve, sep} from 'node:path'
import {fileURLToPath} from 'node:url'
import {leastCoveredFiles} from '../constants.ts'
import {posix, readJson} from './repo.ts'

/** Where the reports go, relative to the repository root; .gitignore lists it. */
export const COVERAGE_DIRECTORY = 'coverage'

export interface Metric {
  covered: number
  total: number
  /** Percent covered, to two decimals; 100 when there is nothing to cover. */
  pct: number
}

export interface FileCoverage {
  file: string
  lines: Metric
  branches: Metric
  functions: Metric
}

export interface WorkspaceCoverage {
  workspace: string
  lines: Metric
  branches: Metric
  functions: Metric
  /** Source files measured, and how many of them no test loaded (all of each counts as uncovered). */
  files: number
  unloaded: number
  /** The HTML report's index and the lcov file, relative to the repository root. */
  html: string
  lcov: string
  /** The files with the most uncovered lines. */
  least: FileCoverage[]
}

/** Source files coverage measures: a workspace's src/, without declarations or tests. */
const SOURCE = /\.(?:[cm]?tsx?|[cm]?jsx?)$/u
const NOT_SOURCE = /\.d\.[cm]?ts$|\.(?:test|spec)\.[cm]?[jt]sx?$/u

function sources(directory: string): string[] {
  if (!existsSync(directory)) return []
  return readdirSync(directory, {recursive: true, withFileTypes: true})
    .filter(entry => entry.isFile() && SOURCE.test(entry.name) && !NOT_SOURCE.test(entry.name))
    .map(entry => join(entry.parentPath, entry.name))
    .toSorted()
}

function inside(directory: string, path: string): boolean {
  return path.startsWith(directory + sep)
}

/**
 * What the processes recorded for scripts in the workspace: its own files and the test build under
 * node_modules/.cache/, not its other dependencies, which other workspaces' tests measure.
 */
function recorded(directory: string, workspace: string): ProcessCov[] {
  if (!existsSync(directory)) return []
  const ownScript = (url: string) => {
    if (!url.startsWith('file:')) return false
    const path = fileURLToPath(url)
    return inside(workspace, path) && (!path.includes(`${sep}node_modules${sep}`) || path.includes(`${sep}node_modules${sep}.cache${sep}`))
  }
  return readdirSync(directory)
    .filter(name => name.endsWith('.json'))
    .map(name => {
      const result = readJson<{result: Profiler.ScriptCoverage[]}>(directory, name)?.result ?? []
      return {result: result.filter(script => ownScript(script.url))}
    })
}

/** A function's name as V8 infers it: its own, or the binding or property it is assigned to; '' for a callback. */
function functionName(node: ts.Node): string {
  const named = node as ts.Node & {name?: ts.Node}
  if (named.name && (ts.isIdentifier(named.name) || ts.isPrivateIdentifier(named.name))) return named.name.text
  if (ts.isConstructorDeclaration(node)) return 'constructor'
  const parent = node.parent
  if (
    (ts.isVariableDeclaration(parent) || ts.isPropertyAssignment(parent) || ts.isPropertyDeclaration(parent)) &&
    ts.isIdentifier(parent.name)
  ) {
    return parent.name.text
  }
  return ''
}

/**
 * The blocks V8 would record for a module loaded but never run: the module and each function in it, none executed. The
 * same shape as a loaded file's uncalled functions, so a file no test loads counts its functions as a loaded one would.
 */
function unexecuted(code: string): Profiler.FunctionCoverage[] {
  const file = ts.createSourceFile('module.js', code, ts.ScriptTarget.Latest, true, ts.ScriptKind.JS)
  const blocks: Profiler.FunctionCoverage[] = [
    {functionName: '', isBlockCoverage: true, ranges: [{startOffset: 0, endOffset: code.length, count: 0}]},
  ]
  const visit = (node: ts.Node) => {
    if (ts.isFunctionLike(node) && 'body' in node && node.body) {
      blocks.push({
        functionName: functionName(node),
        isBlockCoverage: true,
        ranges: [{startOffset: node.getStart(file), endOffset: node.end, count: 0}],
      })
    }
    ts.forEachChild(node, visit)
  }
  visit(file)
  return blocks
}

/** A source file no test loaded: transpiled as the build would, with every line, branch and function uncovered. */
async function uncovered(path: string, executable: Executable): Promise<libCoverage.CoverageMapData> {
  const original = readFileSync(path, 'utf8')
  // Named as the source beside it, so the source map the transpiler writes names the source.
  const output = ts.transpileModule(original, {
    fileName: basename(path),
    compilerOptions: {
      target: ts.ScriptTarget.ES2023,
      module: ts.ModuleKind.ESNext,
      jsx: ts.JsxEmit.ReactJSX,
      sourceMap: true,
    },
  })
  // Named relative to the script beside the source, so the map resolves to the source's own path.
  if (output.sourceMapText === undefined) throw new Error(`TypeScript wrote no source map for ${path}`)
  const script = join(dirname(path), `${basename(path, extname(path))}.coverage.js`)
  const map = new TraceMap(output.sourceMapText, script)
  addMapped(executable, map)
  const converter = v8ToIstanbul(script, 0, {source: output.outputText, originalSource: original, sourceMap: {sourcemap: encodedMap(map)}})
  await converter.load()
  converter.applyCoverage(unexecuted(output.outputText))
  const data = converter.toIstanbul()
  converter.destroy()
  // v8-to-istanbul counts a line no block covers as run (a loaded module's comments and declarations); none of this ran.
  for (const file of Object.values(data)) {
    for (const key of Object.keys(file.s)) file.s[key] = 0
    for (const key of Object.keys(file.f)) file.f[key] = 0
    for (const [key, counts] of Object.entries(file.b)) file.b[key] = counts.map(() => 0)
  }
  return data
}

/** The source lines each source file's emitted code maps back to, by absolute path. */
type Executable = Map<string, Set<number>>

function addMapped(executable: Executable, map: TraceMap) {
  // A source the code maps nothing back to, such as a module of types alone, has no executable lines.
  for (const source of map.resolvedSources) if (!executable.has(source)) executable.set(source, new Set())
  eachMapping(map, mapping => {
    if (mapping.source === null) return
    const lines = executable.get(mapping.source) ?? new Set<number>()
    lines.add(mapping.originalLine)
    executable.set(mapping.source, lines)
  })
}

const MAPPING_URL = /\/\/# sourceMappingURL=(\S+)\s*$/u

/** The source map a built script names, when it names a file beside it. */
function scriptMap(script: string): TraceMap | undefined {
  const url = MAPPING_URL.exec(readFileSync(script, 'utf8'))?.[1]
  if (url === undefined || url.startsWith('data:')) return undefined
  const path = resolve(dirname(script), url)
  return existsSync(path) ? new TraceMap(readFileSync(path, 'utf8'), path) : undefined
}

/** Keeps only the lines (v8-to-istanbul's statements, one a line) the build emitted code for. */
function executableOnly(data: libCoverage.CoverageMapData, executable: Executable) {
  for (const [path, file] of Object.entries(data)) {
    const lines = executable.get(path)
    if (!lines) continue
    const kept = new Set(Object.keys(file.statementMap).filter(key => lines.has(file.statementMap[key]?.start.line ?? 0)))
    file.statementMap = Object.fromEntries(Object.entries(file.statementMap).filter(([key]) => kept.has(key)))
    file.s = Object.fromEntries(Object.entries(file.s).filter(([key]) => kept.has(key)))
  }
}

function metric(summary: libCoverage.Totals): Metric {
  return {covered: summary.covered, total: summary.total, pct: summary.pct}
}

/**
 * The coverage of `workspace` (a path relative to `root`) from what its tests recorded in `directory`, with its reports
 * written to coverage/<workspace>/.
 */
export async function measure(root: string, workspace: string, directory: string): Promise<WorkspaceCoverage> {
  const real = realpathSync(resolve(root, workspace))
  const src = join(real, 'src')
  const map = libCoverage.createCoverageMap({})
  const executable: Executable = new Map()
  const merged = mergeProcessCovs(recorded(directory, real))
  for (const script of merged.result) {
    const path = fileURLToPath(script.url)
    const sourceMap = scriptMap(path)
    if (sourceMap) addMapped(executable, sourceMap)
    const converter = v8ToIstanbul(path, 0, undefined, file => !inside(src, file))
    await converter.load()
    converter.applyCoverage(script.functions)
    const data = converter.toIstanbul()
    converter.destroy()
    executableOnly(data, executable)
    map.merge(data)
  }
  const loaded = new Set(map.files())
  const unloaded = sources(src).filter(path => !loaded.has(path))
  for (const path of unloaded) {
    const data = await uncovered(path, executable)
    executableOnly(data, executable)
    map.merge(data)
  }

  const output = join(root, COVERAGE_DIRECTORY, workspace)
  rmSync(output, {recursive: true, force: true})
  mkdirSync(output, {recursive: true})
  const context = libReport.createContext({dir: output, coverageMap: map, defaultSummarizer: 'nested'})
  reports.create('html', {}).execute(context)
  reports.create('lcovonly', {file: 'lcov.info', projectRoot: realpathSync(root)}).execute(context)

  const files = map.files().map(file => {
    const summary = map.fileCoverageFor(file).toSummary()
    return {
      file: posix(relative(real, file)),
      lines: metric(summary.lines),
      branches: metric(summary.branches),
      functions: metric(summary.functions),
    }
  })
  const total = map.getCoverageSummary()
  const relativeOutput = posix(relative(root, output))
  return {
    workspace,
    lines: metric(total.lines),
    branches: metric(total.branches),
    functions: metric(total.functions),
    files: files.length,
    unloaded: unloaded.length,
    html: `${relativeOutput}/index.html`,
    lcov: `${relativeOutput}/lcov.info`,
    least: files
      .filter(file => file.lines.covered < file.lines.total)
      .toSorted((a, b) => b.lines.total - b.lines.covered - (a.lines.total - a.lines.covered) || a.file.localeCompare(b.file))
      .slice(0, leastCoveredFiles),
  }
}

function cell(value: Metric): string {
  return `${value.pct.toFixed(1)}% (${value.covered}/${value.total})`
}

/** A Markdown table of the workspaces' coverage, for a terminal, a pull request or a job summary. */
export function coverageTable(results: readonly WorkspaceCoverage[]): string {
  const rows = results.map(
    result =>
      `| ${result.workspace} | ${cell(result.lines)} | ${cell(result.branches)} | ${cell(result.functions)} | ${result.files} | ${result.unloaded} |`,
  )
  return ['| Workspace | Lines | Branches | Functions | Files | Not loaded |', '| --- | --- | --- | --- | --- | --- |', ...rows].join('\n')
}

/** Writes coverage/summary.md and coverage/summary.json for the workspaces measured, returning the summary's path. */
export function writeSummary(root: string, results: readonly WorkspaceCoverage[]): string {
  const directory = join(root, COVERAGE_DIRECTORY)
  mkdirSync(directory, {recursive: true})
  const least = results
    .filter(result => result.least.length)
    .map(result => [
      `### ${result.workspace}`,
      '',
      ...result.least.map(file => `- \`${file.file}\`: ${cell(file.lines)} of lines, ${cell(file.branches)} of branches`),
    ])
  const markdown = [
    '## Coverage of the Node tests',
    '',
    'Report only: no threshold applies. A source file no test loads counts as wholly uncovered ("Not loaded").',
    '',
    coverageTable(results),
    '',
    '## Files with the most uncovered lines',
    '',
    ...least.flatMap(lines => [...lines, '']),
  ].join('\n')
  writeFileSync(join(directory, 'summary.md'), markdown)
  writeFileSync(join(directory, 'summary.json'), `${JSON.stringify(results, null, 2)}\n`)
  return `${COVERAGE_DIRECTORY}/summary.md`
}
