#!/usr/bin/env node
// Records what ends browser processes during a Linux CI browser job, and says so when the job fails
// (tools/cli/src/lib/ci-browser-deaths.ts says why). On macOS it samples memory alone: the report says how low it ran,
// though it reads neither the kernel's log nor WebKit's there. The browser action runs it around the suites:
//
//   node tools/scripts/browser-diagnostics.mjs start <directory>    before: notes the time and samples memory
//   node tools/scripts/browser-diagnostics.mjs report <directory>   after a failure: the kernel's and WebKit's logs
//
// `report` writes kernel.log, journal.log (WebKit's processes), both from journald since `start`, and memory.jsonl to the directory, which the failure
// artifact keeps, prints what they say, and always exits 0: it explains a failure, it never makes one.
import {execFileSync, spawn} from 'node:child_process'
import {appendFileSync, existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync} from 'node:fs'
import {join} from 'node:path'
import {fileURLToPath} from 'node:url'
import {browserDiagnosis, fromWebKit, largestProcesses, macMemory} from '../cli/src/lib/ci-browser-deaths.ts'
import {bytesPerKibibyte, memorySampleIntervalMs, memorySampleProcesses, millisecondsPerSecond} from '../cli/src/constants.ts'

const [mode, directory] = process.argv.slice(2)
if (!['start', 'sample', 'report'].includes(mode) || !directory) {
  console.error('Usage: node tools/scripts/browser-diagnostics.mjs start|report <directory>')
  process.exit(2)
}
const path = name => join(directory, name)

/** A `/proc` file's `Key: value` lines. */
function fields(text) {
  const map = new Map()
  for (const line of text.split('\n')) {
    const at = line.indexOf(':')
    if (at > 0) map.set(line.slice(0, at), line.slice(at + 1).trim())
  }
  return map
}
const megabytes = kibibytes => Math.round(Number.parseInt(kibibytes, 10) / bytesPerKibibyte)

const macos = process.platform === 'darwin'

/** The runner's memory now and its largest processes, by resident memory: on macOS from vm_stat, sysctl and ps. */
function sample() {
  if (macos) {
    const total = Number(execFileSync('sysctl', ['-n', 'hw.memsize'], {encoding: 'utf8'}).trim())
    return {
      at: new Date().toISOString(),
      ...macMemory(execFileSync('vm_stat', {encoding: 'utf8'}), total),
      largest: largestProcesses(execFileSync('ps', ['-axo', 'pid=,rss=,comm='], {encoding: 'utf8'}), memorySampleProcesses),
    }
  }
  const memory = fields(readFileSync('/proc/meminfo', 'utf8'))
  const processes = []
  for (const entry of readdirSync('/proc')) {
    if (!/^\d+$/u.test(entry)) continue
    try {
      const status = fields(readFileSync(`/proc/${entry}/status`, 'utf8'))
      const rss = status.get('VmRSS')
      if (rss) processes.push({pid: Number(entry), name: status.get('Name') ?? '?', rssMb: megabytes(rss)})
    } catch {
      // The process ended while it was being read.
    }
  }
  processes.sort((a, b) => b.rssMb - a.rssMb)
  return {
    at: new Date().toISOString(),
    availableMb: megabytes(memory.get('MemAvailable') ?? '0'),
    totalMb: megabytes(memory.get('MemTotal') ?? '0'),
    largest: processes.slice(0, memorySampleProcesses),
  }
}

/** A command's output, or, when it fails, what stopped it: the report goes on without that log, and says so. */
function output(command, args, what) {
  try {
    return {text: execFileSync(command, args, {encoding: 'utf8', maxBuffer: 1 << 28, stdio: ['ignore', 'pipe', 'pipe']})}
  } catch (error) {
    return {
      text: '',
      unread: `Couldn't read ${what} (${command} ${args.join(' ')}): ${error instanceof Error ? error.message.split('\n', 1)[0] : String(error)}`,
    }
  }
}

if (mode === 'start') {
  mkdirSync(directory, {recursive: true})
  writeFileSync(path('started'), `${Math.floor(Date.now() / millisecondsPerSecond)}\n`)
  const sampler = spawn(process.execPath, [fileURLToPath(import.meta.url), 'sample', directory], {detached: true, stdio: 'ignore'})
  writeFileSync(path('sampler.pid'), `${sampler.pid}\n`)
  sampler.unref()
  console.log(`Sampling memory every ${memorySampleIntervalMs / millisecondsPerSecond} s into ${path('memory.jsonl')}`)
} else if (mode === 'sample') {
  const record = () => appendFileSync(path('memory.jsonl'), `${JSON.stringify(sample())}\n`)
  record()
  setInterval(record, memorySampleIntervalMs)
} else if (!existsSync(path('started'))) {
  // A step before the suites failed, so diagnostics never started: no suite ran a browser, and the journal has no
  // time to start from.
  console.log(`Browser diagnostics never started (no ${path('started')}): the job failed before its suites ran.`)
} else {
  // Only a real pid: 0 or a negative one would signal this process's group (a pid file cut short by a full disk).
  const sampler = existsSync(path('sampler.pid')) ? Number.parseInt(readFileSync(path('sampler.pid'), 'utf8'), 10) : Number.NaN
  if (Number.isInteger(sampler) && sampler > 0) {
    try {
      process.kill(sampler)
    } catch {
      // It has stopped already.
    }
  }
  // Both logs from when the job's diagnostics started, so nothing from before the job reads as its own. journald is
  // Linux's; on macOS the report has the memory alone.
  const since = `--since=@${readFileSync(path('started'), 'utf8').trim()}`
  const unreadOnMacos = {text: '', unread: "The kernel's and WebKit's logs aren't read on macOS: only the memory is."}
  const kernel = macos
    ? unreadOnMacos
    : output('sudo', ['-n', 'journalctl', '--no-pager', '-o', 'short-precise', '-k', since], "the kernel's log")
  const journal = macos ? {text: ''} : output('sudo', ['-n', 'journalctl', '--no-pager', '-o', 'short-precise', since], "WebKit's log")
  const webkit = journal.text.split('\n').filter(fromWebKit).join('\n')
  const memory = existsSync(path('memory.jsonl')) ? readFileSync(path('memory.jsonl'), 'utf8') : ''
  const unread = [kernel.unread, journal.unread].filter(Boolean)
  const diagnosis = browserDiagnosis({kernel: kernel.text, journal: webkit, memory, unread})
  const died = diagnosis.died
  // On macOS neither log was read, so that neither reports a death says nothing.
  const lines = macos ? diagnosis.lines.filter(line => !line.startsWith('Neither the kernel nor WebKit')) : diagnosis.lines
  console.log('::group::What ended browser processes during this job (tools/scripts/browser-diagnostics.mjs)')
  for (const line of lines) console.log(line)
  console.log('::endgroup::')
  if (died) {
    const [heading, first] = lines.slice(unread.length)
    console.log(`::warning title=A browser process died during this job::${heading} ${first?.trim() ?? ''}`)
  }
  // After the report, which a full disk (a failure this action expects) mustn't keep from the log.
  try {
    writeFileSync(path('kernel.log'), kernel.text)
    writeFileSync(path('journal.log'), webkit)
  } catch (error) {
    console.log(`The logs couldn't be saved for the artifact: ${error instanceof Error ? error.message : String(error)}`)
  }
}
