import {Worker} from 'node:worker_threads'
import {runInWorker} from './host.js'
import type {ExecuteRequest} from './execute.js'

/** Runs one request in a fresh `worker_threads` Worker, terminated at the deadline. */
export function run(request: ExecuteRequest, deadlineMs: number, signal?: AbortSignal): Promise<unknown> {
  return runInWorker(
    events => {
      const worker = new Worker(new URL('./node-worker-entry.js', import.meta.url))
      worker.on('message', data => events.message(data))
      worker.on('messageerror', () => events.error('uncloneable message'))
      worker.on('error', error => events.error(error.message))
      worker.on('exit', code => events.error(`worker exited with code ${code}`))
      return {
        post: message => {
          // The input is transferred, not copied; a view of shared memory can't be, so it is copied.
          const {buffer} = message.input
          worker.postMessage(message, buffer instanceof ArrayBuffer ? [buffer] : [])
        },
        terminate: () => void worker.terminate(),
      }
    },
    request,
    deadlineMs,
    signal,
  )
}
