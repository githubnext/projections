// Projections' own code starts programs only through one place per language, so a run lists what our code started. In
// the comparator runtime's Node binding this module is that place: `createNativeRulesRuntime` starts the rules runner
// here, once a call, recorded with its purpose, the program, the directory it runs in and how it ended, which
// `started()` (started.ts) returns. The record is an audit trail of our own code, not a guarantee: programs those
// programs start, and third-party libraries that start processes internally, are invisible to it.
import {spawn, type ChildProcessWithoutNullStreams} from 'node:child_process'
import {recordStart, type Started} from './started.js'

/** Starts `program` with `args` and its standard streams piped, recorded (see the module's comment). */
export function launch(purpose: string, program: string, args: readonly string[]): ChildProcessWithoutNullStreams {
  const entry = recordStart(purpose, program, process.cwd())
  const child = spawn(program, args, {stdio: ['pipe', 'pipe', 'pipe'], windowsHide: true})
  const settle = (ended: Partial<Started>) => {
    if (entry.outcome === 'running') Object.assign(entry, ended)
  }
  child.once('exit', (code, signal) =>
    settle(code === null ? {outcome: 'ended', reason: `ended by ${signal ?? 'a signal'}`} : {outcome: 'exited', exitCode: code}),
  )
  // A program that couldn't start has no process; an error after it started is the caller's to handle.
  child.once('error', error => {
    if (child.pid === undefined) settle({outcome: 'not-started', reason: error.message})
  })
  return child
}
