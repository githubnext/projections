// What ended a browser process during a CI browser job (tools/scripts/browser-diagnostics.mjs). When WebKit's web
// process dies mid-test, Playwright fails the request in flight with "Target page, context or browser has been closed",
// whatever killed it: the kernel's OOM killer, a crash in WebKit, or WebKit terminating it itself (over a memory limit,
// unresponsive). Only the runner knows which, so a failed Linux browser job reads the kernel's log and WebKit's own
// release log (journald) and says what each reports, with the runner's memory at its lowest, before the runner goes.
import {browserDeathLinesShown} from '../constants.ts'
import {arrayOf, isNumber, isString, parseJson, shape} from './guards.ts'

/** The runner's memory at one moment, and its largest processes then. */
export interface MemorySample {
  /** When, as the sampler's clock read it (an ISO time). */
  at: string
  availableMb: number
  totalMb: number
  largest: {pid: number; name: string; rssMb: number}[]
}

const isSample = shape({
  at: isString,
  availableMb: isNumber,
  totalMb: isNumber,
  largest: arrayOf(shape({pid: isNumber, name: isString, rssMb: isNumber})),
})

/**
 * Kernel lines that say a process died or was killed: the OOM killer's verdict and its `oom-kill:` summary, a
 * segmentation fault, a trap (JavaScriptCore's `RELEASE_ASSERT` stops in `int3` or `ud2`) and a protection fault.
 */
const kernelDeath = /invoked oom-killer|Out of memory: Killed process|oom-kill:|oom_reaper|segfault at|traps: |general protection fault/u

/**
 * WebKit's release log lines that say one of its processes ended, and why: `processDidTerminate…: reason=Crash`, a
 * connection closed by a web process that crashed, or a process WebKit itself terminated (over its memory limit,
 * unresponsive). The UI process (MiniBrowser) logs them for its web, network and GPU processes.
 */
const webkitTermination =
  /processDidTerminate|requestTermination: reason=|ProcessExited: reason=|didClose: \(web process|Terminating WebProcess|Unable to shrink memory footprint/u

/** What WebKit's line says when a process stopped answering it: not a death (it may answer again), but what comes before one. */
const webkitUnresponsive = 'BecomeUnresponsive'

/** WebKit's processes, as journald names them: the Playwright build's UI process and the WPE port's children. */
const webkitProcess = /\b(?:MiniBrowser|WPEWebProcess|WPENetworkProce(?:ss)?|WPEGPUProcess|WebKitWebProcess)\[\d+\]/u

/** The kernel lines of `log` (`journalctl -k` or `dmesg -T`) that say a process died or was killed. */
export function kernelDeaths(log: string): string[] {
  return log.split(/\r?\n/u).filter(line => kernelDeath.test(line))
}

/** Whether a journal line is one of WebKit's processes'. */
export function fromWebKit(line: string): boolean {
  return webkitProcess.test(line)
}

/** The lines of WebKit's journal (`journalctl -o short-precise`) that say one of its processes ended. */
export function webkitTerminations(journal: string): string[] {
  return journal.split(/\r?\n/u).filter(line => fromWebKit(line) && webkitTermination.test(line))
}

/** The lines of WebKit's journal that say one of its processes stopped responding. */
export function webkitUnresponsiveness(journal: string): string[] {
  return journal.split(/\r?\n/u).filter(line => fromWebKit(line) && line.includes(webkitUnresponsive))
}

/** The samples a memory log holds (one JSON object a line), skipping any line cut short when the sampler stopped. */
export function memorySamples(log: string): MemorySample[] {
  const samples: MemorySample[] = []
  for (const line of log.split(/\r?\n/u)) {
    if (!line.trim()) continue
    try {
      samples.push(parseJson(line, isSample, 'A memory sample'))
    } catch {
      // The sampler was stopped mid-write.
    }
  }
  return samples
}

/** The sample with the least memory available. */
export function lowestMemory(samples: readonly MemorySample[]): MemorySample | undefined {
  let lowest: MemorySample | undefined
  for (const sample of samples) {
    if (!lowest || sample.availableMb < lowest.availableMb) lowest = sample
  }
  return lowest
}

/** What the runner saw: its kernel log, WebKit's journal and its memory samples, and the logs it couldn't read. */
export interface RunnerLogs {
  kernel: string
  journal: string
  memory: string
  /** Why a log couldn't be read, one line each: an empty log is then no evidence that nothing died. */
  unread?: readonly string[]
}

/** What a failed browser job prints: whether any process died, and the lines that say so. */
export interface BrowserDiagnosis {
  died: boolean
  lines: string[]
}

/** At most `shown` of `lines`, then how many more there are. */
function listed(lines: readonly string[], shown: number): string[] {
  const more = lines.length - shown
  return [...lines.slice(0, shown).map(line => `  ${line.trim()}`), ...(more > 0 ? [`  … and ${more} more (in the artifact)`] : [])]
}

/** The memory line: the lowest available and the largest processes then. */
function memoryLine(lowest: MemorySample | undefined): string {
  if (!lowest) return 'Memory: no samples.'
  const largest = lowest.largest.map(item => `${item.name} ${item.rssMb} MB`).join(', ')
  return `Memory: at its lowest, ${lowest.availableMb} of ${lowest.totalMb} MB available (${lowest.at})${largest ? `; largest processes then: ${largest}` : ''}.`
}

/** What the kernel and WebKit say ended a process during the job, and the runner's memory at its lowest. */
export function browserDiagnosis(logs: RunnerLogs, shown = browserDeathLinesShown): BrowserDiagnosis {
  const kernel = kernelDeaths(logs.kernel)
  const webkit = webkitTerminations(logs.journal)
  const unresponsive = webkitUnresponsiveness(logs.journal)
  const lines: string[] = [...(logs.unread ?? [])]
  const processes = (found: readonly string[]) => (found.length === 1 ? 'a process' : 'processes')
  if (kernel.length) lines.push(`The kernel killed or stopped ${processes(kernel)}:`, ...listed(kernel, shown))
  if (webkit.length) lines.push(`WebKit says ${processes(webkit)} ended:`, ...listed(webkit, shown))
  if (unresponsive.length) lines.push(`WebKit says ${processes(unresponsive)} stopped responding:`, ...listed(unresponsive, shown))
  if (!kernel.length && !webkit.length) lines.push('Neither the kernel nor WebKit reports a process that died during this job.')
  lines.push(memoryLine(lowestMemory(memorySamples(logs.memory))))
  return {died: kernel.length > 0 || webkit.length > 0, lines}
}
