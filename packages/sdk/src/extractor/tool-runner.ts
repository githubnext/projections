// The SDK's tool runner: a program run from an argument list, never through a shell
// (.decisions/0033-no-shell-string-parsing.md), with exactly the environment it's given, its stdout bounded and the end of
// its stderr kept, as every SDK runs a tool. The runner supervises the extractor's whole process tree and bounds it by
// the definition's `execution.timeoutMs`; a tool stays in that tree, so the runner's timeout stops it with the extractor.
// It starts the tool through launch.ts, which records it.
import {closeSync, fstatSync, mkdtempSync, openSync, readSync, rmSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join} from 'node:path'
import {SHOWN_TOOL_BYTES} from './constants.ts'
import {MAX_STDERR, MAX_STDOUT} from './constants/contract.generated.ts'
import {launchSync} from './launch.ts'
import {ToolError, ToolFailedError, ToolNotStartedError, ToolOutputTooLargeError, oneLine} from './tool-error.ts'
import {sdkMessage} from './words.ts'

/** What a tool wrote, when it ran to a usable result. */
export interface ToolOutput {
  /** Its stdout, as UTF-8. */
  readonly stdout: string
  /** The end of its stderr: its last `MAX_STDERR` bytes, from the start of a line, after a note when it wrote more. */
  readonly stderr: string
}

/** How to run a tool: what `Request.run` takes besides the program and its arguments. */
export interface ToolOptions {
  /**
   * What the extractor is doing by running it, in your words: when it fails, the failure's summary leads with it,
   * whichever summaries the extractor chose (`'Building the application'` gives `Building the application failed: npm
   * exited with exit code 1`). The summary is shared beyond the run's log: you are responsible for it holding no tool
   * output and no secret. It's said on one line, its whitespace runs made single spaces; a blank one is none.
   */
  readonly purpose?: string | undefined
  /** The directory it runs in: the project's directory (`request.root`) unless this says otherwise. */
  readonly cwd?: string | undefined
  /** What it reads on stdin: a string as UTF-8, or bytes as they are; nothing without it. */
  readonly stdin?: string | Uint8Array | undefined
  /** Its own environment variables, set over the base environment and the definition's grants. */
  readonly environment?: Readonly<Record<string, string>> | undefined
  /** The most it may write to stdout, in bytes: never more than the request's `maxToolOutput`. */
  readonly maxStdout?: number | undefined
  /** Whether to check trust first (the default); `false` for a tool that runs no repository code. */
  readonly requireTrust?: boolean | undefined
}

/** A tool's run, as {@link runTool} takes it. */
export interface ToolRun {
  readonly cwd: string
  readonly stdin: string | Uint8Array | undefined
  readonly environment: Readonly<Record<string, string>>
  readonly limit: number
  /** The extraction's limit when `limit` is the run's own, lower `maxStdout`. */
  readonly extractionLimit?: number | undefined
  readonly purpose: string | undefined
}

/** What precedes the kept end of a longer output. */
const OMITTED = '[earlier output omitted]\n'

/**
 * The last `maximum` bytes of `bytes`, from the start of a line, after {@link OMITTED} when anything was left out: a line
 * the cut falls inside is left out whole, since its end alone can hold what its start would have marked, such as a URL's
 * password without its `://`.
 */
export function tail(bytes: Uint8Array, maximum: number): string {
  if (bytes.length <= maximum) return Buffer.from(bytes).toString('utf8')
  let kept = bytes.subarray(bytes.length - maximum)
  if (bytes[bytes.length - maximum - 1] !== '\n'.charCodeAt(0)) {
    const newline = kept.indexOf('\n'.charCodeAt(0))
    kept = newline < 0 ? kept.subarray(kept.length) : kept.subarray(newline + 1)
  }
  return OMITTED + Buffer.from(kept).toString('utf8')
}

/** What a failed tool said: the end of its stderr or, for a tool that reports errors on stdout, of its stdout. */
function saidBy(stdout: Uint8Array, stderr: string): string {
  const blank = (stderr.startsWith(OMITTED) ? stderr.slice(OMITTED.length) : stderr).trim() === ''
  const said = blank && Buffer.from(stdout).toString('utf8').trim() !== '' ? Buffer.from(stdout).toString('utf8') : stderr
  return tail(Buffer.from(said.replace(/^[\r\n]+/u, ''), 'utf8'), SHOWN_TOOL_BYTES)
}

/**
 * The end of what `run` writes to stderr, its last `MAX_STDERR` bytes and one more to tell whether the cut falls between
 * lines, and what it returns: stderr goes to a file in a private temporary directory, never to a buffer `maxBuffer`
 * bounds, so a tool may write any amount of it.
 */
function withStderrFile<T>(run: (descriptor: number) => T): [T, Uint8Array] {
  const directory = mkdtempSync(join(tmpdir(), 'projections-tool-'))
  try {
    const descriptor = openSync(join(directory, 'stderr'), 'w+')
    try {
      const result = run(descriptor)
      const size = fstatSync(descriptor).size
      const kept = Buffer.alloc(Math.min(size, MAX_STDERR + 1))
      readSync(descriptor, kept, 0, kept.length, size - kept.length)
      return [result, kept]
    } finally {
      closeSync(descriptor)
    }
  } finally {
    rmSync(directory, {recursive: true, force: true})
  }
}

/** Fails unless `argv` is a nonempty argument list without NULs. */
function checkArguments(tool: string, args: readonly string[]): void {
  if (!tool || [tool, ...args].some(part => typeof part !== 'string' || part.includes('\0'))) {
    throw new TypeError('Extractor command must be a nonempty argv without NULs')
  }
}

/** The UTF-8 text of `stdout`, failing for bytes that aren't UTF-8. */
function decoded(tool: string, stdout: Uint8Array, purpose: string | undefined): string {
  try {
    return new TextDecoder('utf-8', {fatal: true}).decode(stdout)
  } catch (error) {
    throw new ToolError('Extractor tool stdout is not UTF-8', tool, 'Extractor tool stdout is not UTF-8', {
      purpose,
      cause: error,
      said: sdkMessage('sdk.tool-stdout-not-utf8'),
    })
  }
}

/**
 * Runs `tool` with `args` as `run` says, without a shell, and waits for it to exit. Stdout is bounded to `run.limit`
 * bytes (at most `MAX_STDOUT`): a tool that writes more fails, saying how much it wrote, counted up to `MAX_STDOUT`. Only
 * the end of stderr is kept ({@link tail}).
 */
export function runTool(tool: string, args: readonly string[], run: ToolRun): ToolOutput {
  checkArguments(tool, args)
  const purpose = oneLine(run.purpose)
  const limit = Math.min(Math.max(run.limit, 0), MAX_STDOUT)
  const [ran, ending] = withStderrFile(descriptor =>
    launchSync(tool, args, {
      purpose,
      cwd: run.cwd,
      env: run.environment,
      input: run.stdin ?? '',
      // Only stdout is buffered, and bounded; stderr goes to the file.
      maxBuffer: MAX_STDOUT,
      stdio: ['pipe', 'pipe', descriptor],
      shell: false,
      windowsHide: true,
    }),
  )
  // A tool that didn't start has no process; one that stopped reading stdin (EPIPE) or overflowed stdout (ENOBUFS) did.
  if (ran.error && !ran.pid) throw new ToolNotStartedError(tool, {purpose, cause: ran.error})
  const overflowed = (ran.error as NodeJS.ErrnoException | undefined)?.code === 'ENOBUFS' && ran.stdout.length > MAX_STDOUT
  if (overflowed || ran.stdout.length > limit) {
    throw new ToolOutputTooLargeError(tool, limit, overflowed ? undefined : ran.stdout.length, {
      purpose,
      extractionLimit: run.extractionLimit,
    })
  }
  const stderr = tail(ending, MAX_STDERR)
  if (ran.status !== 0) {
    const stdout = Buffer.from(ran.stdout).toString('utf8')
    throw new ToolFailedError(tool, {exitCode: ran.status, signal: ran.signal, stdout, stderr, said: saidBy(ran.stdout, stderr)}, {purpose})
  }
  return {stdout: decoded(tool, ran.stdout, purpose), stderr}
}
