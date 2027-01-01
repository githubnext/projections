// What the comparator runtime's Node binding started, which `launch.ts` records (see its comment). Apart from it so the record's types
// need no Node types.
import {maxStarted} from './constants.js'

/** One program this package started. */
export interface Started {
  /** The program as it was given: a path, or a name looked up on `PATH`. */
  program: string
  /** What the package was doing by starting it. */
  purpose: string
  /** The directory it ran in. */
  directory: string
  /** Whether it is still running, exited (`exitCode`), was ended by a signal, or couldn't start (`reason`). */
  outcome: 'running' | 'exited' | 'ended' | 'not-started'
  exitCode?: number
  reason?: string
}

const record: Started[] = []

/**
 * What this package has started in this process, oldest first (the latest 500 at most).
 *
 * @returns The record, which later starts add to.
 */
export function started(): readonly Started[] {
  return record
}

/** Adds a start of `program` for `purpose` in `directory` to the record, as running, and returns it to settle. */
export function recordStart(purpose: string, program: string, directory: string): Started {
  const entry: Started = {program, purpose, directory, outcome: 'running'}
  record.push(entry)
  if (record.length > maxStarted) record.splice(0, record.length - maxStarted)
  return entry
}
