import {rm} from 'node:fs/promises'
import {rmSync} from 'node:fs'
import path from 'node:path'
import {createNativeEngine} from '@githubnext/projections-engine/native'
import type {Comparison} from '@githubnext/projections-engine'
import type {ExtractorContext} from '../src/shared.ts'
import type {Extraction} from '../src/types.ts'
import type {Diagnostic, Warned} from '../src/report.ts'
import {installToolchain, packageRoot, runHelper} from './helper.ts'

export {helper, installPackages, installToolchain, runHelper} from './helper.ts'

/** A helper invocation; `checkout` is the repository checkout holding its installed packages. */
export type HelperContext = Omit<ExtractorContext, 'toolchain'> & {checkout?: string}

const engine = createNativeEngine()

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
