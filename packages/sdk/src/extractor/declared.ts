// Paths as a definition declares them (an input, a subject anchor or a glob anchor): `/` is their only separator on
// every system, and their `.` and `..` steps are resolved by their text, as the Rust SDK's `declared` and `lexical` do
// (decision 0218).
import {say} from './messages.ts'

/**
 * Fails, with the shared words saying to use `/`, when `path`, a path as a definition declares it (an input, a subject
 * anchor or a glob anchor), holds a `\`. A declared path has `/` as its only separator on every system, so a `\` is
 * refused rather than read as a separator on Windows and a file-name character elsewhere. A file the revision lists
 * may still hold one in its name where the system allows it, as the Rust SDK's `declared` has it.
 */
export function refuseBackslash(path: string): void {
  if (path.includes('\\')) throw new RangeError(say('pathBackslash', {path}))
}

/** Whether `pattern` has a `.` or `..` step, which a declared path and a glob anchor resolve by their text. */
export const hasDotSteps = (pattern: string) => pattern.split('/').some(step => step === '.' || step === '..')

/**
 * `pattern`, a path or glob in the project, with its `.` and empty steps dropped and each `..` resolved against the
 * step before it, by their text alone; the `..` steps that climb out of the project stay at its start.
 */
export function lexical(pattern: string): string {
  const steps: string[] = []
  for (const step of pattern.split('/')) {
    if (step === '' || step === '.') continue
    else if (step === '..' && steps.length > 0 && steps.at(-1) !== '..') steps.pop()
    else steps.push(step)
  }
  return steps.join('/')
}
