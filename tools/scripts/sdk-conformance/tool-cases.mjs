// How the conformance runner (../sdk-conformance.mjs) judges a failures case that runs tools: what the report keeps out
// of its summary, and whether it names the tool's program.
import {existsSync} from 'node:fs'
import {basename} from 'node:path'
import {RAN_SUFFIX} from './prepare.mjs'

/**
 * Why a failures case whose tools were given and wrote `secrets` fails: its report repeats one, or isn't a failure with
 * the exit status expected. What the SDK says instead is its own.
 */
/** Whether `given` can't run here: its tools are sh scripts, which Windows can't run. */
export const unrunnable = given => Boolean(given.tools) && process.platform === 'win32'

/** What a summary line adds for `unrun` cases left out for want of a POSIX shell. */
export const unrunNote = unrun => (unrun > 0 ? ` (${unrun} more need a POSIX shell, which Windows hasn't)` : '')

export function keptSecrets(testCase, answer) {
  // A tool that never ran (no sh, a driver that raised another error) would leave nothing to keep out.
  const unrun = testCase.tools.filter(tool => !existsSync(tool.ran))
  if (unrun.length > 0) return `the case's tools didn't all run: ${unrun.map(tool => tool.command?.[0] ?? tool.shell).join(', ')}`
  const written = JSON.stringify(answer.value)
  const repeated = testCase.secrets.filter(secret => written.includes(secret))
  if (repeated.length > 0) return `the report repeats ${repeated.join(', ')}: ${written}`
  const {exit, report} = answer.value ?? {}
  // A report the runner would refuse (no protocol version, an empty summary) keeps nothing out of anything.
  const summary = report?.failure?.summary
  const readable = report?.protocolVersion === testCase.stdin.protocolVersion && typeof summary === 'string' && summary.trim() !== ''
  if (exit !== testCase.expected.exit || !readable) {
    return `expected a failure report with protocol version ${testCase.stdin.protocolVersion} and a summary, and exit status ${testCase.expected.exit}, got ${written}`
  }
  // The first tool's program, by its file name: its runner knows it; a command line is never parsed for it.
  const program = basename(testCase.tools[0].ran, RAN_SUFFIX)
  if (testCase.named && !summary.includes(program)) return `expected the summary to name ${program}, got ${JSON.stringify(summary)}`
  if (testCase.unnamed && summary.includes(program)) return `expected the summary not to name ${program}, got ${JSON.stringify(summary)}`
  // What the extractor was doing, in its author's words, leads.
  const lead = `${testCase.purposed} failed: `
  if (testCase.purposed !== undefined && !summary.startsWith(lead))
    return `expected the summary to start ${JSON.stringify(lead)}, got ${JSON.stringify(summary)}`
  return undefined
}
