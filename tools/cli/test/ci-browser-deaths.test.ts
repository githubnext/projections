import assert from 'node:assert/strict'
import test from 'node:test'
import {
  browserDiagnosis,
  kernelDeaths,
  largestProcesses,
  macMemory,
  lowestMemory,
  memorySamples,
  webkitTerminations,
  webkitUnresponsiveness,
} from '../src/lib/ci-browser-deaths.ts'

// As `dmesg -T` prints them on a hosted Ubuntu runner, with a line that says nothing died.
const oom =
  '[Wed Dec 16 00:33:34 2026] Out of memory: Killed process 92568 (WPEWebProcess) total-vm:74470588kB, anon-rss:2930120kB, file-rss:0kB, shmem-rss:12kB, UID:1001 pgtables:9000kB oom_score_adj:0'
const oomSummary =
  '[Wed Dec 16 00:33:34 2026] oom-kill:constraint=CONSTRAINT_NONE,nodemask=(null),cpuset=/,mems_allowed=0,global_oom,task=WPEWebProcess,pid=92568,uid=1001'
const segfault =
  '[Wed Dec 16 00:33:34 2026] WPEWebProcess[4242]: segfault at 0 ip 00007f3c1b2a5e3d sp 00007ffd5c3f9a40 error 4 in libWPEWebKit-2.0.so.1[7f3c19000000+3a00000]'
const trap =
  '[Wed Dec 16 00:33:34 2026] traps: WPEWebProcess[4243] trap int3 ip:7f3c1b2a5e3d sp:7ffd5c3f9a40 error:0 in libWPEWebKit-2.0.so.1'
const balloon = '[Wed Dec 16 01:05:09 2026] hv_balloon: Max. dynamic memory size: 16384 MB'
// As `log show --style compact` prints macOS's kernel: memorystatus killing a process under memory pressure, and a
// memorystatus line that kills nothing.
const jetsam =
  '2026-12-31 17:33:10.123 Df kernel[0:1a2b] memorystatus: killing_top_process pid 48213 [Google Chrome for Testing] (vm-compressor-space-shortage 0) 1843200KB - memorystatus_available_pages: 2481'
const pressure = '2026-12-31 17:33:09.001 Df kernel[0:1a2b] memorystatus: memorystatus_available_pages: 3100 pressure level: warning'

// As `journalctl -o short-precise` prints WebKit's release log: two lines that say a web process ended, one that
// doesn't, and another program's line that only reads like one.
const terminated =
  'Dec 16 00:33:34.123456 runnervm MiniBrowser[23887]: 0x7a - [PID=92568] WebProcessProxy::processDidTerminateOrFailedToLaunch: reason=Crash'
const pageTerminated =
  'Dec 16 00:33:34.123500 runnervm MiniBrowser[23887]: 0x7b - [pageProxyID=4681, webPageID=4682, PID=92568] WebPageProxy::processDidTerminate: (pid 92568), reason=Crash'
const loaded =
  'Dec 16 00:33:30.000001 runnervm MiniBrowser[23887]: 0x7b - [pageProxyID=4681, webPageID=4682, PID=92568] WebPageProxy::didCommitLoadForFrame: frameID=1, isMainFrame=0'
const unresponsive =
  'Dec 16 00:32:22.000001 runnervm MiniBrowser[23887]: 0x7b - [pageProxyID=4681, webPageID=4682, PID=92568] WebPageProxy::processDidBecomeUnresponsive:'
const elsewhere = 'Dec 16 00:33:31.000001 runnervm node[1234]: requestTermination: reason=Crash'

const sample = (at: string, availableMb: number) =>
  JSON.stringify({at, availableMb, totalMb: 15983, largest: [{pid: 92568, name: 'WPEWebProcess', rssMb: 2861}]})

test("kernelDeaths keeps the OOM killer, segmentation faults, traps and macOS's memorystatus kills, and nothing else", () => {
  assert.deepEqual(kernelDeaths([balloon, oom, oomSummary, segfault, trap].join('\n')), [oom, oomSummary, segfault, trap])
  assert.deepEqual(kernelDeaths([pressure, jetsam].join('\n')), [jetsam])
})

test("webkitTerminations keeps WebKit's own lines that say a process ended, and not one that stopped responding", () => {
  const journal = [loaded, unresponsive, terminated, elsewhere, pageTerminated].join('\n')
  assert.deepEqual(webkitTerminations(journal), [terminated, pageTerminated])
  assert.deepEqual(webkitUnresponsiveness(journal), [unresponsive])
})

test('the lowest memory sample is found, past a line the sampler was stopped writing', () => {
  const samples = memorySamples([sample('00:33:00', 8100), sample('00:33:30', 412), sample('00:33:35', 7900), '{"at":"00:33'].join('\n'))
  assert.equal(samples.length, 3)
  assert.equal(lowestMemory(samples)?.availableMb, 412)
})

test('browserDiagnosis says what killed the web process, and the memory at its lowest', () => {
  const {died, lines} = browserDiagnosis({kernel: [balloon, oom].join('\n'), journal: terminated, memory: sample('00:33:30', 412)})
  assert.equal(died, true)
  assert.deepEqual(lines, [
    'The kernel killed or stopped a process:',
    `  ${oom}`,
    'WebKit says a process ended:',
    `  ${terminated}`,
    'Memory: at its lowest, 412 of 15983 MB available (00:33:30); largest processes then: WPEWebProcess 2861 MB.',
  ])
})

test('a process that stopped responding is context, not a death, and a log that could not be read is said first', () => {
  assert.deepEqual(
    browserDiagnosis({kernel: '', journal: unresponsive, memory: '', unread: ["Couldn't read the kernel's log (…): denied"]}),
    {
      died: false,
      lines: [
        "Couldn't read the kernel's log (…): denied",
        'WebKit says a process stopped responding:',
        `  ${unresponsive}`,
        'Neither the kernel nor WebKit reports a process that died during this job.',
        'Memory: no samples.',
      ],
    },
  )
})

test('browserDiagnosis says when nothing died, and lists only so many lines of each kind', () => {
  assert.deepEqual(browserDiagnosis({kernel: balloon, journal: loaded, memory: ''}), {
    died: false,
    lines: ['Neither the kernel nor WebKit reports a process that died during this job.', 'Memory: no samples.'],
  })
  const many = browserDiagnosis({kernel: [oom, segfault, trap].join('\n'), journal: '', memory: ''}, 1)
  assert.deepEqual(many.lines.slice(0, 3), ['The kernel killed or stopped processes:', `  ${oom}`, '  … and 2 more (in the artifact)'])
})

test("macMemory reads macOS's vm_stat: free, inactive and speculative pages are available", () => {
  const vmStat = [
    'Mach Virtual Memory Statistics: (page size of 16384 bytes)',
    'Pages free:                                    83701.',
    'Pages active:                                1714447.',
    'Pages inactive:                              1711528.',
    'Pages speculative:                               982.',
    'Pages wired down:                             368508.',
    '"Translation faults":                    11531099502.',
  ].join('\n')
  // (83701 + 1711528 + 982) pages of 16 KiB.
  assert.deepEqual(macMemory(vmStat, 7 * 1024 ** 3), {availableMb: 28066, totalMb: 7168})
  assert.deepEqual(macMemory('', 1024 ** 3), {availableMb: 0, totalMb: 1024})
})

test('largestProcesses reads ps -axo pid=,rss=,comm=, largest first, by name', () => {
  const ps = [
    '    1  28672 /sbin/launchd',
    '  342  96496 /usr/libexec/logd',
    ' 9001 2097152 /Applications/Playwright/WebKit.app/Contents/MacOS/WebKitWebProcess',
    'garbage',
  ]
  assert.deepEqual(largestProcesses(ps.join('\n'), 2), [
    {pid: 9001, name: 'WebKitWebProcess', rssMb: 2048},
    {pid: 342, name: 'logd', rssMb: 94},
  ])
})
