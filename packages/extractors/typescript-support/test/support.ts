import {spawn} from 'node:child_process'
import {cp, mkdir, readFile, rm} from 'node:fs/promises'
import {existsSync, rmSync} from 'node:fs'
import {createRequire} from 'node:module'
import path from 'node:path'
import {fileURLToPath} from 'node:url'
import {createNativeEngine} from '@githubnext/projections-engine/native'
import type {Comparison} from '@githubnext/projections-engine'
import type {ExtractorContext} from '../src/shared.ts'
import type {Extraction} from '../src/types.ts'
import type {Diagnostic, Warned} from '../src/report.ts'

/** A helper invocation; `checkout` is the repository checkout holding its installed packages. */
export type HelperContext = Omit<ExtractorContext, 'toolchain'> & {checkout?: string}

const packageRoot = fileURLToPath(new URL('../', import.meta.url))
export const helper = path.join(packageRoot, 'dist/extractor.mjs')
const require = createRequire(import.meta.url)
const engine = createNativeEngine()

/**
 * Installs the workspace's lockfile-pinned `typescript` into a repository checkout,
 * as the project's own package manager would.
 */
export async function installToolchain(checkout: string): Promise<string> {
  await mkdir(path.join(checkout, 'node_modules'), {recursive: true})
  const source = path.dirname(require.resolve('typescript/package.json'))
  await cp(source, path.join(checkout, 'node_modules/typescript'), {recursive: true})
  return checkout
}

// Test files run in separate processes, so each process installs its own checkout.
const sharedCheckout = path.join(packageRoot, `test/fixtures/.toolchain-${process.pid}`)
let prepared: Promise<string> | undefined
/** One repository checkout with the project's packages installed, shared by every test in a run. */
export function toolchain(): Promise<string> {
  prepared ??= (async () => {
    await rm(sharedCheckout, {recursive: true, force: true})
    await installToolchain(sharedCheckout)
    // An exit listener runs synchronously: work it starts asynchronously never finishes.
    process.once('exit', () => {
      rmSync(sharedCheckout, {recursive: true, force: true})
    })
    return sharedCheckout
  })()
  return prepared
}

/** Runs the bundled helper as the native CLI does: request on stdin, extraction on stdout. */
export async function runHelper(
  id: string,
  input: unknown,
  checkout: string,
  {node = process.execPath, args = [], options = []}: {node?: string; args?: string[]; options?: string[]} = {},
): Promise<{status: number | null; stdout: string; stderr: string}> {
  const child = spawn(node, [...args, helper, id, checkout, ...options], {stdio: ['pipe', 'pipe', 'pipe']})
  let stdout = ''
  let stderr = ''
  child.stdout.setEncoding('utf8').on('data', (chunk: string) => {
    stdout += chunk
  })
  child.stderr.setEncoding('utf8').on('data', (chunk: string) => {
    stderr += chunk
  })
  child.stdin.end(JSON.stringify(input))
  const status = await new Promise<number | null>((resolve, reject) => {
    child.once('error', reject)
    child.once('close', resolve)
  })
  return {status, stdout, stderr}
}

/** A helper's failure: its stderr, and the failure report it wrote on stdout, if it wrote one. */
export class HelperFailure extends Error {
  readonly report: {failure: {summary: string; first?: Diagnostic}} | undefined
  constructor(message: string, report: HelperFailure['report']) {
    super(message)
    this.report = report
  }
}

/** Whether `value` is a failure report: the helper wrote one on stdout. */
const isReport = (value: unknown): value is NonNullable<HelperFailure['report']> =>
  typeof value === 'object' && value !== null && 'failure' in value

/** Runs the helper; its extraction, with any warnings it reported beside it, which the Engine doesn't read. */
const collect = async (context: HelperContext): Promise<Warned<Extraction>> => {
  const checkout = context.checkout ?? (await toolchain())
  const input = context.input
  const {definition} = input.projection
  if (typeof definition.extractor !== 'string') throw new TypeError('The helper runs a built-in extractor, by id')
  const result = await runHelper(definition.extractor, input, checkout, {
    options: context.only === undefined ? [] : ['--only', context.only],
  })
  if (result.status !== 0) {
    const parsed: unknown = result.stdout ? JSON.parse(result.stdout) : undefined
    throw new HelperFailure(result.stderr.trim() || `Helper exited with ${result.status}`, isReport(parsed) ? parsed : undefined)
  }
  const {warnings, ...extraction} = JSON.parse(result.stdout) as Warned<Extraction>
  await engine.normalize(extraction)
  return warnings ? {...extraction, warnings} : extraction
}
export const collectTypeScript = collect
export const canonicalize = async (extraction: Extraction): Promise<string> => (await engine.canonicalize(extraction)).canonical
/** Runs the default comparator; `changed` is true when any change is reported. */
export const compareExtractions = async (before: Extraction, after: Extraction): Promise<Comparison & {changed: boolean}> => {
  const comparison = await engine.compare(before, after)
  return {...comparison, changed: comparison.changes.length > 0}
}
/** Labels of after-side entities the comparison reports as modified. */
export const modifiedLabels = (comparison: Comparison, after: Extraction): Set<string | undefined> =>
  new Set(
    comparison.changes
      .filter(change => change.collection === 'entities' && change.status === 'modified')
      .flatMap(change => change.after.map(id => after.entities.find(entity => entity.id === id)?.label)),
  )

/**
 * Installs workspace packages and their runtime dependency closure into a checkout's
 * flat `node_modules`, as the project's own package manager would, so nothing
 * resolves from the workspace above the checkout.
 */
export async function installPackages(checkout: string, names: string[]): Promise<string> {
  const pending: [name: string, from: string][] = names.map(name => [name, packageRoot])
  const installed = new Set<string>()
  while (pending.length) {
    const [name, from] = pending.shift() as [string, string]
    if (installed.has(name)) continue
    installed.add(name)
    // Not every package exports its manifest, so it is found the way Node walks `node_modules`.
    const manifest = createRequire(path.join(from, 'package.json'))
      .resolve.paths(name)
      ?.map(directory => path.join(directory, name, 'package.json'))
      .find(file => existsSync(file))
    if (!manifest) throw new Error(`${name} is not installed in the workspace`)
    const source = path.dirname(manifest)
    await cp(source, path.join(checkout, 'node_modules', name), {recursive: true, dereference: true})
    const {dependencies = {}} = JSON.parse(await readFile(manifest, 'utf8')) as {dependencies?: Record<string, string>}
    for (const dependency of Object.keys(dependencies)) pending.push([dependency, source])
  }
  return checkout
}
