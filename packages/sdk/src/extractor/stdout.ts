// Writing a document to stdout whole, before anything else happens: an extractor may exit right after, as fail() does,
// and a write still queued on a pipe would be cut off.
import {writeSync} from 'node:fs'
import {FULL_PIPE_FIRST_WAIT_MS, FULL_PIPE_LONGEST_WAIT_MS} from './constants.ts'

/** Whether `error` says the pipe is full for now and the write should be tried again. */
const busy = (error: unknown): boolean => error instanceof Error && 'code' in error && error.code === 'EAGAIN'

/** What a write to a full pipe waits on, which nothing wakes: `Atomics.wait` sleeps without spinning. */
const pause = new Int32Array(new SharedArrayBuffer(Int32Array.BYTES_PER_ELEMENT))

/**
 * Writes all of `text` to the file descriptor `fd` before it returns, waiting out a pipe that is full for now: a
 * little longer each time it is still full, up to a bound, rather than spinning while its reader catches up.
 */
export function writeAll(fd: number, text: string): void {
  const bytes = Buffer.from(text, 'utf8')
  let offset = 0
  let wait = FULL_PIPE_FIRST_WAIT_MS
  while (offset < bytes.length) {
    try {
      offset += writeSync(fd, bytes, offset)
      wait = FULL_PIPE_FIRST_WAIT_MS
    } catch (error) {
      if (!busy(error)) throw error
      Atomics.wait(pause, 0, 0, wait)
      wait = Math.min(wait * 2, FULL_PIPE_LONGEST_WAIT_MS)
    }
  }
}
