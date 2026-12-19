// The reader: where @githubnext/projections-prisma gets a contract: the committed `contract.json` the definition names or the revision holds, or,
// with `inputs.emit`, one the project's own Prisma 8 emits for this run. Prisma 8 projects commit the contract (its
// docs check it in CI with `git diff --exit-code`), so reading it runs nothing. Emitting runs the project's
// configuration and contract source, its own code, so it needs `--trust`. Neither installs or downloads anything.
import {spawnSync} from 'node:child_process'
import {lstatSync, mkdtempSync, readFileSync, rmSync, writeFileSync} from 'node:fs'
import {createRequire} from 'node:module'
import {tmpdir} from 'node:os'
import path from 'node:path'
import {pathToFileURL} from 'node:url'
import type {Analysis} from './items.ts'
import {EMIT_TIMEOUT_MS, MAX_CONTRACT_BYTES, MAX_EMIT_OUTPUT_BYTES} from './constants.ts'
import type {Request} from '@githubnext/projections-sdk/extractor'
import {OptionsError, parseOptions} from '@githubnext/projections-sdk/extractor/options'
import {Type, type Static} from 'typebox'
import {parseContract} from './contract.ts'
import {nameEveryNamespace} from './ids.ts'

/** What the reader reads of a run: the examined revision and the definition's inputs. */
export interface ContractRequest {
  /** The project's directory in the examined revision; paths are relative to it. */
  readonly root: string
  /** The revision's files, relative to `root`. */
  readonly files: readonly string[]
  /** The definition's `inputs`. */
  readonly inputs: Readonly<Record<string, unknown>>
  /** Whether the run is trusted (`--trust`), which `inputs.emit` needs. */
  readonly trusted: boolean
  /** Where the project's packages are installed, when not in `root`. */
  readonly checkout?: string | undefined
}

/** What the reader reads of an extractor request: from stdin, or from `fixtureRequest` in a test. */
export function contractRequest(request: Request): ContractRequest {
  return {root: request.root, files: request.files(), inputs: request.inputs, trusted: request.trusted, checkout: request.checkout}
}

/** The contract reader's options, the definition's `inputs`, as JSON Schema (TypeBox). */
export const CONTRACT_OPTIONS = Type.Object(
  {
    /** The committed contract to read; otherwise the revision's one `contract.json` that Prisma emitted. */
    contract: Type.Optional(Type.String({minLength: 1, description: 'The committed contract.json to read'})),
    /** Emit the contract with the project's Prisma 8 instead of reading a committed one. Needs `--trust`. */
    emit: Type.Optional(Type.Boolean({description: "Emit the contract with the project's own Prisma 8; needs --trust"})),
    /** The Prisma config to emit with; otherwise Prisma's own default, `prisma.config.ts`. */
    config: Type.Optional(Type.String({minLength: 1, description: 'With emit, the Prisma config to emit with'})),
    /** `all`: name the default database schema in IDs too (`table:public/User`); otherwise it's left out. */
    namespaces: Type.Optional(
      Type.Union([Type.Literal('all'), Type.Literal('named')], {description: 'Whether IDs name the default database schema'}),
    ),
  },
  {additionalProperties: false},
)

/** The definition's inputs, read. */
export type Options = Static<typeof CONTRACT_OPTIONS>

/** The default `config` Prisma's CLI reads, named in evidence for an emitted contract. */
const DEFAULT_CONFIG = 'prisma.config.ts'

/** The definition's options, parsed once against `CONTRACT_OPTIONS`; an `OptionsError` names each problem. */
export function contractOptions(request: ContractRequest): Options {
  const options = parseOptions(CONTRACT_OPTIONS, request.inputs)
  if (options.contract !== undefined && options.emit === true) {
    throw new OptionsError([{path: 'inputs.emit', message: 'is an alternative to inputs.contract: name one'}])
  }
  return options
}

/** A repository-relative path, `/`-separated, that stays within the repository. */
function inside(relative: string): string {
  const segments = relative
    .replaceAll('\\', '/')
    .split('/')
    .filter(segment => segment !== '' && segment !== '.')
  if (relative.startsWith('/') || /^[A-Za-z]:/u.test(relative) || segments.includes('..')) {
    throw new Error(`Path must stay within the repository: ${relative}`)
  }
  return segments.join('/')
}

function readText(request: ContractRequest, relative: string): string {
  const file = path.join(request.root, inside(relative))
  const stat = lstatSync(file)
  if (!stat.isFile() || stat.size > MAX_CONTRACT_BYTES) {
    throw new Error(`${relative} must be a regular file of at most ${MAX_CONTRACT_BYTES} bytes`)
  }
  return readFileSync(file, 'utf8')
}

/** Whether a file is a contract Prisma emitted rather than another `contract.json`: it has the contract's own fields. */
function isContract(text: string): boolean {
  try {
    const value: unknown = JSON.parse(text)
    return typeof value === 'object' && value !== null && 'targetFamily' in value && 'storage' in value
  } catch {
    return false
  }
}

/** Contracts Prisma keeps for itself: migration snapshots, and installed packages' fixtures. */
function isCandidate(file: string): boolean {
  const segments = file.split('/')
  return segments.at(-1) === 'contract.json' && !segments.includes('node_modules') && !segments.includes('migrations')
}

/**
 * The revision's committed contract: `inputs.contract`, or the one `contract.json` Prisma emitted. `undefined` when the
 * revision has none (one from before the project adopted Prisma 8), so the extraction is absent.
 */
export function committed(request: ContractRequest, options: Options): {source: string; text: string} | undefined {
  if (options.contract !== undefined) {
    const source = inside(options.contract)
    return request.files.includes(source) ? {source, text: readText(request, source)} : undefined
  }
  const found = request.files
    .filter(isCandidate)
    .map(source => ({source, text: readText(request, source)}))
    .filter(({text}) => isContract(text))
  if (found.length > 1) {
    throw new Error(
      `The revision holds ${found.length} Prisma contracts (${found.map(({source}) => source).join(', ')}): name the one to read in inputs.contract`,
    )
  }
  return found[0]
}

/** The project's Prisma 8 command line, `@prisma/orm-toolchain`'s, as its own installation resolves it. */
function toolchain(request: ContractRequest): string {
  const from = request.checkout ?? request.root
  try {
    return createRequire(path.join(from, 'package.json')).resolve('@prisma/orm-toolchain/cli')
  } catch (error) {
    throw new Error(
      `@githubnext/projections-prisma's inputs.emit runs the project's own Prisma 8 (@prisma/orm-toolchain), which isn't installed in ${from}. ` +
        "Install the project's dependencies (for example `npm ci`) before running Projections, or commit contract.json and leave out inputs.emit. Projections installs nothing.",
      {cause: error},
    )
  }
}

/** The contract the project's Prisma 8 emits for the revision, into a directory of its own, offline. */
export function emitted(request: ContractRequest, options: Options): {source: string; text: string} {
  if (!request.trusted) {
    throw new Error(
      "@githubnext/projections-prisma's inputs.emit runs the project's Prisma config and contract source, its own code: run with --trust, or commit contract.json and leave out inputs.emit",
    )
  }
  const cli = toolchain(request)
  const output = mkdtempSync(path.join(tmpdir(), 'projections-prisma-'))
  try {
    const script = path.join(output, 'prisma.mjs')
    writeFileSync(script, `import {runOrmBin} from ${JSON.stringify(pathToFileURL(cli).href)}\nawait runOrmBin()\n`)
    const config = options.config === undefined ? [] : ['--config', inside(options.config)]
    const run = spawnSync(process.execPath, [script, 'contract', 'emit', '--output-path', path.join(output, 'contract'), ...config], {
      cwd: request.root,
      // Prisma's CLI reports usage unless told not to; extraction reaches no network.
      env: {...process.env, DO_NOT_TRACK: '1', PRISMA_DISABLE_TELEMETRY: '1'},
      encoding: 'utf8',
      timeout: EMIT_TIMEOUT_MS,
      maxBuffer: MAX_EMIT_OUTPUT_BYTES,
    })
    if (run.error) throw new Error(`prisma contract emit failed to run: ${run.error.message}`, {cause: run.error})
    if (run.status !== 0) {
      const said = `${run.stdout}${run.stderr}`.trim()
      throw new Error(`prisma contract emit failed (exit ${run.status ?? 'signal'})${said ? `:\n${said}` : ''}`)
    }
    return {source: options.config ?? DEFAULT_CONFIG, text: readFileSync(path.join(output, 'contract', 'contract.json'), 'utf8')}
  } finally {
    rmSync(output, {recursive: true, force: true})
  }
}

/** The reader: the contract a run reads, or `undefined` when the revision has none to read. */
export function read(request: ContractRequest, options: Options = contractOptions(request)): Analysis | undefined {
  const found = options.emit ? emitted(request, options) : committed(request, options)
  if (found === undefined) return undefined
  const contract = parseContract(found.text, found.source)
  if (options.namespaces === 'all') nameEveryNamespace(contract)
  return {contract, source: found.source, emitted: options.emit === true}
}
