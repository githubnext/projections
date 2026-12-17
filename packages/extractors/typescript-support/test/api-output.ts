// typescript-public-api's output, byte for byte, on every fixture its tests run: each helper run's stdout (the
// extraction with its warnings, or the failure report), exit status and stderr (the full explanation of a failure,
// and warnings) are the ones the helper wrote before typescript-public-api became a composition of its library.
// `PROJECTIONS_UPDATE_GOLDEN=1` writes them instead. A test file pins its runs with `pinApiOutput`, and `runHelper`
// checks each run of typescript-public-api against the golden of the test running it, by the order the test starts
// its runs in.
import assert from 'node:assert/strict'
import {createHash} from 'node:crypto'
import {mkdir, readFile, writeFile} from 'node:fs/promises'
import {tmpdir} from 'node:os'
import path from 'node:path'
import {after, afterEach, beforeEach} from 'node:test'
import {fileURLToPath} from 'node:url'

/** The extractor whose runs are pinned. */
export const PINNED = 'typescript-public-api'

/** One helper run as the golden holds it. */
interface Run {
  readonly status: number | null
  /** The helper's stdout: parsed when it is JSON, kept formatted; the helper writes it on one line. */
  readonly stdout: unknown
  readonly stderr: string
}

const goldens = fileURLToPath(new URL('./fixtures/typescript-output/', import.meta.url))
const fixtures = fileURLToPath(new URL('./fixtures/', import.meta.url))
const update = process.env.PROJECTIONS_UPDATE_GOLDEN === '1'
/** Characters of a test's name kept in its golden's file name, before the hash that makes it unique. */
const NAME_CHARACTERS = 80
/** Hexadecimal characters of the hash of a test's full name in its golden's file name. */
const HASH_CHARACTERS = 12

/** The test running now, its runs so far, and what the file's tests wrote, by golden file. */
let current: {file: string; name: string; runs: number; mismatches: string[]} | undefined
const written = new Map<string, Run[]>()
const loaded = new Map<string, Promise<readonly Run[] | undefined>>()
const names = new Map<string, string>()

/** The golden file of a test: its name, shortened, and a hash of its full name. */
function goldenFile(file: string, name: string): string {
  const slug = name
    .toLowerCase()
    .replaceAll(/[^a-z0-9]+/gu, '-')
    .replaceAll(/^-|-$/gu, '')
    // A file named like a tsconfig is checked as one.
    .replaceAll('tsconfig', 'ts-config')
    .slice(0, NAME_CHARACTERS)
  const hash = createHash('sha256').update(name).digest('hex').slice(0, HASH_CHARACTERS)
  return path.join(goldens, file, `${slug}-${hash}.json`)
}

/** Pin the output of every typescript-public-api run of the calling test file's tests, under `file`. */
export function pinApiOutput(file: string): void {
  beforeEach(t => {
    current = {file, name: t.name, runs: 0, mismatches: []}
  })
  // A test that expects its run to fail (`assert.rejects` without a pattern) still fails on a run that differs.
  afterEach(() => {
    const mismatches = current?.mismatches ?? []
    current = undefined
    assert.deepEqual(mismatches, [], 'a run differs from its golden')
  })
  after(async () => {
    if (!update) return
    for (const [golden, runs] of written) {
      await mkdir(path.dirname(golden), {recursive: true})
      await writeFile(golden, `${JSON.stringify({test: names.get(golden), runs}, null, 2)}\n`)
    }
  })
}

/** The host directories a run may name, each with the placeholder that stands for it. */
const hostDirectories: readonly (readonly [string, string])[] = [
  [fixtures, '<fixtures>/'],
  [`${tmpdir()}${path.sep}`, '<tmp>/'],
]

/** A host directory and the rest of the path it starts, up to a space or a quote. */
const hostPath = (directory: string): RegExp => new RegExp(`${directory.replaceAll(/[\\^$.*+?()[\]{}|]/gu, '\\$&')}[^\\s'"\x60]*`, 'gu')

/**
 * A host directory as a run may write it: as it is, and, on Windows, with each `\` doubled, as protocol prose escapes
 * the compiler's text (`C:\\work`). The escaped form, the longer, comes first.
 */
const spellings = (directory: string): string[] => [...new Set([directory.replaceAll('\\', '\\\\'), directory])]

/**
 * Host paths a run may name, as placeholders: the fixtures' random directories and the system's temporary directory
 * differ from run to run, and a path below one is written with `/`, whatever the platform's separator.
 */
function placeless(text: string): string {
  let placed = text
  for (const [directory, placeholder] of hostDirectories) {
    for (const spelled of spellings(directory)) {
      placed = placed.replaceAll(hostPath(spelled), found => `${placeholder}${found.slice(spelled.length).replaceAll(/\\+/gu, '/')}`)
    }
  }
  return placed.replaceAll(/\.(run|checkout|toolchain)-[\w-]+/gu, '.$1-<id>')
}

/** `value` with every string in it `placeless`. */
function placelessJson(value: unknown): unknown {
  if (typeof value === 'string') return placeless(value)
  if (Array.isArray(value)) return value.map(placelessJson)
  if (typeof value === 'object' && value !== null) {
    return Object.fromEntries(Object.entries(value).map(([key, item]) => [placeless(key), placelessJson(item)]))
  }
  return value
}

/** The helper's stdout, parsed before host paths are placed, so a JSON-escaped path is read as the path it is. */
function parsed(stdout: string): unknown {
  let value: unknown
  try {
    value = JSON.parse(stdout)
  } catch {
    return placeless(stdout)
  }
  return placelessJson(value)
}

/** The runs a golden file holds. */
function goldenRuns(text: string): readonly Run[] {
  const golden: unknown = JSON.parse(text)
  const runs: unknown = typeof golden === 'object' && golden !== null ? Reflect.get(golden, 'runs') : undefined
  if (!Array.isArray(runs)) throw new TypeError('A golden holds its runs')
  return runs.map((run: unknown): Run => {
    if (typeof run !== 'object' || run === null) throw new TypeError('A golden run is an object')
    const status: unknown = Reflect.get(run, 'status')
    const stderr: unknown = Reflect.get(run, 'stderr')
    const valid = (typeof status === 'number' || status === null) && typeof stderr === 'string'
    if (!valid) throw new TypeError('A golden run has a status and stderr')
    return {status, stdout: Reflect.get(run, 'stdout'), stderr}
  })
}

/** The stdout a golden holds, as the helper writes it. */
function stdoutOf(run: Run): string {
  return typeof run.stdout === 'string' ? run.stdout : JSON.stringify(run.stdout)
}

/** Check (or, updating, record) one run of the pinned extractor against the golden of the test running it. */
export async function checkApiOutput(result: {status: number | null; stdout: string; stderr: string}): Promise<void> {
  if (!current) return
  const golden = goldenFile(current.file, current.name)
  const index = current.runs++
  const run: Run = {status: result.status, stdout: parsed(result.stdout), stderr: placeless(result.stderr)}
  if (update) {
    const runs = written.get(golden) ?? []
    runs[index] = run
    written.set(golden, runs)
    names.set(golden, current.name)
    return
  }
  let runs = loaded.get(golden)
  if (!runs) {
    runs = readFile(golden, 'utf8').then(goldenRuns, () => undefined)
    loaded.set(golden, runs)
  }
  const test = current
  const expected = (await runs)?.[index]
  try {
    assert.ok(expected, `${test.name}: no golden for its run ${index + 1} in ${golden} (PROJECTIONS_UPDATE_GOLDEN=1 writes it)`)
    assert.equal(run.status, expected.status, `${test.name}: run ${index + 1}'s exit status`)
    assert.equal(stdoutOf(run), stdoutOf(expected), `${test.name}: run ${index + 1}'s stdout`)
    assert.equal(run.stderr, expected.stderr, `${test.name}: run ${index + 1}'s stderr`)
  } catch (error) {
    test.mismatches.push(error instanceof Error ? error.message : String(error))
    throw error
  }
}
