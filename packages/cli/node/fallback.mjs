// What `@githubnext/projections-sdk/extractor` loads when the extractor's project has no SDK installed (register.cjs):
// the module this Projections ships. As the extractor exits, it says so on stderr, last, where the runner, which keeps
// stderr's end, finds it however the extractor wrote its output, and records it among the extraction's limitations
// (packages/cli/src/node.rs). On a line of its own, whatever the extractor last wrote, and written whole before the
// process ends: an exit listener can't wait for a pipe, and stderr may still be full of what the extractor wrote.
import {writeSync} from 'node:fs'

export * from './extractor.mjs'

const NOTICE =
  '\nwarning: No @githubnext/projections-sdk is installed for this extractor, so it ran with the copy bundled with the Projections CLI. Install the SDK in its project to pin the version it runs with.\n'
// How long a write to a full pipe first waits, and at most, as the SDK's own `writeAll` does (FULL_PIPE_*_WAIT_MS).
const FIRST_WAIT_MS = 1
const LONGEST_WAIT_MS = 64
const STDERR = 2

const pause = new Int32Array(new SharedArrayBuffer(Int32Array.BYTES_PER_ELEMENT))

process.on('exit', () => {
  const bytes = Buffer.from(NOTICE, 'utf8')
  let offset = 0
  let wait = FIRST_WAIT_MS
  while (offset < bytes.length) {
    try {
      offset += writeSync(STDERR, bytes, offset)
      wait = FIRST_WAIT_MS
    } catch (error) {
      if (error?.code !== 'EAGAIN') throw error
      Atomics.wait(pause, 0, 0, wait)
      wait = Math.min(wait * 2, LONGEST_WAIT_MS)
    }
  }
})
