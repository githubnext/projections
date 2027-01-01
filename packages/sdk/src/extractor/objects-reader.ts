// Blobs of a commit's tree read on demand, synchronously, by one `git cat-file --batch` a worker thread keeps running:
// each read waits for the worker's answer on a shared signal (./objects.ts lists the tree and reads through it).
import {MessageChannel, type MessagePort, Worker, receiveMessageOnPort} from 'node:worker_threads'
import {MILLISECONDS_PER_SECOND, READER_WAIT_MS} from './constants.ts'
import {type Start, WORKER_LAUNCH} from './launch.ts'
import {followed} from './worker-starts.ts'

/** The file Git reads as an empty configuration on this platform. */
const noConfiguration = () => (process.platform === 'win32' ? 'NUL' : '/dev/null')

/** The variable a Projections bridge sets to the absolute path of the Git it found outside the examined repository. */
export const GIT_VARIABLE = 'PROJECTIONS_GIT'

/** Its value when the bridge found no Git there: nothing that needs Git runs one by name instead. */
export const NO_GIT = '-'

/** What a step that needs Git fails with when the bridge found none. */
export const GIT_NEEDED = 'git is needed on PATH, outside the repository: install Git'

/** Why the SDK starts Git, as the record of the programs it started says it (launch.ts). */
export const GIT_PURPOSE = 'Reading the revision with Git'

/**
 * The Git to start: the one `PROJECTIONS_GIT` names when it is set, as the runner sets it for a built-in, so no lookup by
 * name (Windows' searches the working directory first) chooses it; else `git` on `PATH`. When it is `-`, the runner
 * found no Git outside the repository, and this throws rather than run one by name.
 */
export function gitProgram(): string {
  const named = process.env[GIT_VARIABLE]
  if (named === NO_GIT) throw new Error(GIT_NEEDED)
  else if (named === undefined || named === '') return 'git'
  else return named
}

/**
 * The Git to start ({@link gitProgram}), and its arguments and environment for the Git directory `directory`, configured as the runner configures it: no system
 * or global configuration, hooks, pager, filesystem monitor, replacement objects, optional locks, prompts or fetching of
 * missing objects.
 */
export function git(directory: string, args: readonly string[]): {program: string; argv: string[]; env: NodeJS.ProcessEnv} {
  return {
    program: gitProgram(),
    argv: ['--git-dir', directory, '--no-pager', '-c', 'core.fsmonitor=false', '-c', 'core.hooksPath=/dev/null', ...args],
    env: {
      ...process.env,
      GIT_CONFIG_NOSYSTEM: '1',
      GIT_CONFIG_GLOBAL: noConfiguration(),
      GIT_NO_REPLACE_OBJECTS: '1',
      GIT_OPTIONAL_LOCKS: '0',
      GIT_TERMINAL_PROMPT: '0',
      GIT_NO_LAZY_FETCH: '1',
    },
  }
}

/**
 * The worker that keeps `git cat-file --batch` running: it reads `{blob, limit}` requests, and answers each on `port`
 * with the blob's bytes (`data`) or why it can't (`error`), then wakes the reader waiting on `signal`. Each answer also
 * carries what became of the Git it starts (`events`: started, not started, ended or stopped), which the reader records
 * (launch.ts), as the worker can't. CommonJS, as an evaluated worker runs.
 */
const READER = String.raw`
const {parentPort, workerData} = require('node:worker_threads')
${WORKER_LAUNCH}
const {program, argv, env, signal, port, tree} = workerData
const flag = new Int32Array(signal)
// An error that ends the worker is posted where a read takes its answer, which it can do while it waits: the worker's
// 'error' event reaches the extractor only once its event loop runs again.
process.on('uncaughtExceptionMonitor', error => {
  port.postMessage({failed: error instanceof Error ? error.message : String(error)})
})
// However the worker ends (an error, or code it was started with that exits), the reader waiting is woken to say so.
process.on('exit', () => {
  Atomics.store(flag, 0, 2)
  Atomics.notify(flag, 0)
})
let batch
let stopped
// What git wrote past the read in hand (none, as one read waits for the next), or a header not yet whole.
let leftover = Buffer.alloc(0)
let pending
// What became of the Git started since the last answer, which the next one carries.
let events = []
const answer = message => {
  pending = undefined
  port.postMessage({...message, events}, message.data ? [message.data.buffer] : [])
  events = []
  Atomics.store(flag, 0, 1)
  Atomics.notify(flag, 0)
}
const missing = blob => 'Git object ' + blob + ' is missing from the tree ' + tree
// The read's header, once whole: its size is known before its body arrives, and a body over the bound is dropped as it
// comes, never held, so the next read stays in step.
const header = () => {
  const end = leftover.indexOf(10)
  if (end < 0) return false
  const fields = leftover.subarray(0, end).toString('utf8').split(' ')
  leftover = leftover.subarray(end + 1)
  // An object git doesn't have: a header alone, with no body.
  if (fields.length === 2 && fields[1] === 'missing') {
    answer({error: missing(pending.blob)})
    return false
  }
  // A header no body's size can be read from: what follows can't be kept in step, so git starts again for the next read.
  if (fields.length !== 3 || !/^[0-9]+$/.test(fields[2])) {
    const blob = pending.blob
    restart()
    answer({error: 'git answered for Git object ' + blob + ' in a form that cannot be read'})
    return false
  }
  pending.size = Number(fields[2])
  pending.remaining = pending.size + 1
  pending.chunks = []
  // Another object, or one that isn't a file's (a tree a malformed entry names): its body is read past, then refused.
  if (fields[0] !== pending.blob || fields[1] !== 'blob') {
    pending.refused = 'Git object ' + pending.blob + ' in the tree ' + tree + ' is a ' + fields[1] + ', not a file'
  }
  return true
}
// Stops the git in use, its answers dropped, so the next read starts another.
const restart = () => {
  batch.removeAllListeners('exit')
  batch.removeAllListeners('error')
  batch.on('error', () => {})
  batch.stdout.removeAllListeners('data')
  batch.kill()
  events.push({stopped: true})
  batch = undefined
  leftover = Buffer.alloc(0)
}
const finish = () => {
  if (pending.refused) return answer({error: pending.refused})
  if (pending.size > pending.limit) return answer({error: 'exceeds ' + pending.limit + ' bytes'})
  const body = Buffer.concat(pending.chunks, pending.size + 1)
  if (body[pending.size] !== 10) return answer({error: 'Truncated Git object ' + pending.blob})
  answer({data: Uint8Array.prototype.slice.call(body, 0, pending.size)})
}
const step = () => {
  while (pending && leftover.length) {
    if (pending.size === undefined && !header()) return
    if (!pending) return
    const part = leftover.subarray(0, pending.remaining)
    leftover = leftover.subarray(part.length)
    pending.remaining -= part.length
    if (pending.size <= pending.limit && !pending.refused) pending.chunks.push(part)
    if (pending.remaining === 0) finish()
  }
}
const end = why => {
  stopped = why
  if (pending) answer({error: why})
}
parentPort.on('message', request => {
  if (stopped) return answer({error: stopped})
  if (!batch) {
    const started = launchInWorker(program, argv, {env, stdio: ['pipe', 'pipe', 'ignore']})
    batch = started
    events.push({launched: true})
    batch.on('error', error => {
      if (started.pid === undefined) events.push({notStarted: error.message})
      end('Could not start git, which reading the revision needs')
    })
    batch.on('exit', (code, how) => {
      events.push({ended: [code, how]})
      end('git exited with exit code ' + code)
    })
    batch.stdin.on('error', () => {})
    batch.stdout.on('data', chunk => {
      leftover = leftover.length ? Buffer.concat([leftover, chunk]) : chunk
      step()
    })
  }
  pending = {blob: request.blob, limit: request.limit, size: undefined}
  batch.stdin.write(request.blob + '\n')
  step()
})
`

/** The reader's signal: waiting for an answer, answered, or stopped (it ended, and will answer no more). */
const WAITING = 0
const ANSWERED = 1
const STOPPED = 2

/**
 * Waits on `flag` until the reader answers or stops, at most `timeout` milliseconds in all: a wake-up that finds it
 * still waiting (a notify left over from the read before) waits on, within the same deadline.
 */
export function awaitAnswer(flag: Int32Array, timeout: number): 'answered' | 'stopped' | 'timed-out' {
  const deadline = performance.now() + timeout
  for (;;) {
    const state = Atomics.load(flag, 0)
    if (state === ANSWERED) return 'answered'
    else if (state === STOPPED) return 'stopped'
    const remaining = deadline - performance.now()
    if (remaining <= 0) return 'timed-out'
    Atomics.wait(flag, 0, WAITING, remaining)
  }
}

/** Why a read fails when the reader ended without saying why (`outcome`). */
function unanswered(outcome: 'answered' | 'stopped' | 'timed-out'): string {
  if (outcome === 'timed-out') return `The Git object reader gave no answer within ${READER_WAIT_MS / MILLISECONDS_PER_SECOND} seconds`
  else return 'The Git object reader stopped before it answered'
}

/** Every read's failure once the worker threw `reason`. */
function failure(reason: string): string {
  return `The Git object reader failed: ${reason}`
}

/** The error the worker posted as it ended, when `message` is that post. */
function failed(message: unknown): string | undefined {
  if (typeof message === 'object' && message !== null && 'failed' in message && typeof message.failed === 'string') {
    return message.failed
  } else return undefined
}

/** What `message`, the worker's answer to a read, says: the blob's bytes, or why it can't read it. */
function answered(message: unknown): Uint8Array | string {
  if (typeof message !== 'object' || message === null) return 'the reader gave no answer'
  if ('data' in message && message.data instanceof Uint8Array) return message.data
  else if ('error' in message && typeof message.error === 'string') return message.error
  else return 'the reader gave no answer'
}

/** The `git cat-file --batch` a worker keeps running for one Git directory, read one blob at a time. */
export class Batch {
  readonly #worker: Worker
  readonly #port: MessagePort
  readonly #flag: Int32Array
  readonly #program: string
  /** The latest Git the worker started, as the record of the programs started holds it. */
  #start: Start | undefined
  /** Why the reader ended, once it has: every read after says so. */
  #stopped: string | undefined

  constructor(directory: string, tree: string) {
    const signal = new SharedArrayBuffer(Int32Array.BYTES_PER_ELEMENT)
    const {port1, port2} = new MessageChannel()
    const {program, argv, env} = git(directory, ['cat-file', '--batch'])
    this.#program = program
    this.#worker = new Worker(READER, {
      eval: true,
      // The reader is CommonJS, whatever flags the extractor runs with (`--input-type=module`, a loader).
      execArgv: [],
      workerData: {program, argv, env, signal, port: port2, tree},
      transferList: [port2],
    })
    // A reader left open never keeps the extractor running.
    this.#worker.unref()
    // A worker that throws reports it here once the event loop runs again: the reader stops, and the extractor goes on.
    // A read that finds it stopped first takes the same reason from the port (`#reported`).
    this.#worker.on('error', (error: unknown) => {
      this.#stopped ??= failure(error instanceof Error ? error.message : String(error))
      this.close()
    })
    this.#port = port1
    this.#flag = new Int32Array(signal)
  }

  /**
   * The blob `blob`, at most `limit` bytes. The wait is bounded, and a reader that ended fails this read and every one
   * after it: the event loop, where the worker's own events would arrive, doesn't run while a read waits.
   */
  read(blob: string, limit: number): Uint8Array {
    if (this.#stopped) throw new Error(this.#stopped)
    // Ready for this read, unless the reader stopped since the last one: a stop is never overwritten.
    if (Atomics.compareExchange(this.#flag, 0, ANSWERED, WAITING) === STOPPED) this.#fail('stopped')
    this.#worker.postMessage({blob, limit})
    const outcome = awaitAnswer(this.#flag, READER_WAIT_MS)
    // An answer posted just before the reader stopped is still the answer.
    const message: unknown = receiveMessageOnPort(this.#port)?.message
    this.#start = followed(message, this.#program, GIT_PURPOSE, this.#start)
    if (message === undefined || failed(message) !== undefined) this.#fail(outcome, message)
    const answer = answered(message)
    if (answer instanceof Uint8Array) return answer
    throw new Error(answer)
  }

  /**
   * Stops the reader, which gave no answer (`outcome`), and fails the read: this one and every one after it, with the
   * error that ended the worker when it posted one (`message`, or one still on the port).
   */
  #fail(outcome: 'answered' | 'stopped' | 'timed-out', message?: unknown): never {
    this.#stopped = this.#reported(message) ?? unanswered(outcome)
    this.close()
    throw new Error(this.#stopped)
  }

  /** Why the worker ended, as it posted it: in `message`, or in a message still on the port. */
  #reported(message: unknown): string | undefined {
    let reason = failed(message)
    while (reason === undefined) {
      const next = receiveMessageOnPort(this.#port)
      if (next === undefined) break
      this.#start = followed(next.message, this.#program, GIT_PURPOSE, this.#start)
      reason = failed(next.message)
    }
    return reason === undefined ? undefined : failure(reason)
  }

  /** Stops the reader: its worker, and with it the `git cat-file --batch` it runs, whose input then ends. */
  close(): void {
    if (this.#start?.running) this.#start.stopped()
    this.#port.close()
    void this.#worker.terminate()
  }
}
