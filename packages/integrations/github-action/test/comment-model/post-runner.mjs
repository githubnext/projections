// Runs a checkout's real post.mjs synchronously, so a model's pure transitions can call it: the script runs in a worker
// (post-worker.mjs) against an in-memory GitHub API, and this thread waits for its answer. Answers are remembered by
// their request, so exploring many interleavings runs each distinct comment step once.
import {createHash} from 'node:crypto'
import {MessageChannel, Worker, receiveMessageOnPort} from 'node:worker_threads'

/** The most requests one worker answers: each imports post.mjs afresh, and a module is never freed. */
const requestsPerWorker = 2000

/**
 * A runner of the post.mjs at `post` (a path): `run({index, event, runId, api})` gives `{comments, log, error}`, the
 * comments the API holds after it ran, the start of what it logged, and the error it failed with, if any.
 * @param {string} post
 */
export function postRunner(post) {
  const signal = new SharedArrayBuffer(4)
  const flag = new Int32Array(signal)
  let worker
  let port
  let answered = 0
  const start = () => {
    worker?.terminate()
    const channel = new MessageChannel()
    worker = new Worker(new URL('./post-worker.mjs', import.meta.url), {
      workerData: {post, signal, port: channel.port2},
      transferList: [channel.port2],
    })
    worker.unref()
    port = channel.port1
    answered = 0
  }
  const answers = new Map()
  return {
    run(request) {
      const key = createHash('sha256').update(JSON.stringify(request)).digest('base64')
      if (!answers.has(key)) {
        if (!worker || answered === requestsPerWorker) start()
        answered++
        Atomics.store(flag, 0, 0)
        worker.postMessage(request)
        Atomics.wait(flag, 0, 0)
        const {comments, log, error} = receiveMessageOnPort(port).message
        answers.set(key, {comments: comments.map(comment => ({body: comment.body})), log: log.slice(0, 5).join('\n'), error})
      }
      const {comments, log, error} = answers.get(key)
      return {comments: [...comments], log: log.split('\n'), error}
    },
    close: () => worker?.terminate(),
  }
}
