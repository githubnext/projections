// How render.mjs runs the CLI and says why a run failed. No dependencies.
import {launch} from '../launch.mjs'
import {maxCliOutput} from './lib.mjs'

/**
 * Runs `command` for `purpose` (through launch.mjs, which records it), keeping at most maxCliOutput bytes of each of its output streams and draining the rest: the CLI
 * prints a whole extraction or change list before it draws, which can be far larger than a buffer should hold. With a
 * `timeout` in milliseconds, a run still going once it passes it is stopped and says so with `timedOut`, so a caller
 * needn't guess from a clock why it stopped.
 * @param {string} purpose
 * @param {string} command
 * @param {string[]} args
 * @param {{timeout?: number} & import('node:child_process').SpawnOptions} [options]
 * @returns {Promise<{status: number | null, signal: NodeJS.Signals | null, timedOut: boolean, stdout: string, stderr: string}>}
 */
export function runBounded(purpose, command, args, {timeout, ...options} = {}) {
  return new Promise((resolve, reject) => {
    const child = launch(purpose, command, args, {...options, stdio: ['ignore', 'pipe', 'pipe']})
    const kept = {stdout: [], stderr: []}
    const sizes = {stdout: 0, stderr: 0}
    for (const stream of ['stdout', 'stderr']) {
      child[stream].on('data', chunk => {
        const room = maxCliOutput - sizes[stream]
        if (room > 0) kept[stream].push(chunk.subarray(0, room))
        sizes[stream] += chunk.length
      })
    }
    let timedOut = false
    const timer =
      timeout === undefined
        ? undefined
        : setTimeout(() => {
            if (child.exitCode !== null || child.signalCode !== null) return
            timedOut = true
            child.kill()
          }, timeout)
    child.on('error', error => {
      clearTimeout(timer)
      reject(error)
    })
    child.on('close', (status, signal) => {
      clearTimeout(timer)
      resolve({
        status,
        signal,
        timedOut,
        stdout: Buffer.concat(kept.stdout).toString('utf8'),
        stderr: Buffer.concat(kept.stderr).toString('utf8'),
      })
    })
  })
}

/** The CLI's own error line, without its prefix, or how its run ended when it printed none. */
export function cliFailure(result) {
  const ended = result.status === null && result.signal ? `stopped by ${result.signal}` : `exit status ${result.status}`
  const lines = (result.stderr || ended).trim().split(/\r?\n/u)
  return (lines.findLast(line => /^projections: (?!(?:note|warning): )/u.test(line)) ?? lines.at(-1)).replace(/^projections: /u, '')
}
