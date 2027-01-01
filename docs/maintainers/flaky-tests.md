# Flaky tests

No suite retries a failed test to hide it. The one exception is the renderer
harness's WebKit on Apple silicon, which retries a failed test once for its Wasm
tier-up bug. A test that fails and then passes on the same commit is a bug in
the test or in the code it tests.

## Finding them

CI's history shows them without running anything. Look for a job that failed and
then passed on a re-run of the same run, or that failed on `main` and passed on
the next push with no related change.
`gh api repos/githubnext/projections/actions/runs/<id>/jobs?filter=all` lists
every attempt's jobs. Each job's log names its failed tests: Playwright's
`1) [project] › file:line › title` lines and cargo-nextest's `FAIL [` lines.

A test that fails with "Target page, context or browser has been closed" in the
middle of a request, with nothing in the test closing it, lost its browser
process. A failed Linux browser job says what ended it, in its "What ended
browser processes" step: the kernel's log since the job started (the OOM killer,
a segmentation fault, a trap), WebKit's own release log (a process that crashed,
one WebKit terminated, or one that stopped responding first) and the runner's
memory at its lowest. The job's failure artifact keeps those logs under
`_temp/browser-diagnostics/`.

On macOS the same step reads the kernel's memorystatus kills (`log show`), the
SIGKILL macOS sends a process under memory pressure, and the runner's memory,
but not WebKit's log. It runs after the macOS browser suites and after the macOS
Rust suites, whose snapshots start Chrome. A Rust job's failure artifact is
`public-rust-failure-macOS-<slice>`.

## Reproducing them

Repeat the test alone, then under the load CI puts on it. In CI, a 2-core runner
runs two Playwright workers:

- Playwright's `--repeat-each 20` with `--workers 2`, beside a busy CPU.
- Chromium with its CPU throttled: `Emulation.setCPUThrottlingRate` through a
  CDP session (`page.context().newCDPSession(page)`). This turns a timing flake
  into a failure that happens every run, which makes a good regression test.

Prove a fix with a fresh 20× repeat that passes, and show that the regression
test fails without the fix.

## Causes so far

- **Motion on the wall clock.** A move timed by `requestAnimationFrame`
  timestamps jumps most of its way after one slow frame. A move advances by at
  most a bounded step each painted frame, and renders its step in that frame.
- **Focus taken back late.** A Radix menu returns focus to its button in a task
  after it closes. An `aria-modal` dialog that opens just after it must keep
  focus inside itself.
- **A port found free, then used later.** By the time it's used, it may be
  another test's. Find it free just before it's used.
- **Time budgets with little slack.** An expiry 200 ms apart from the test's
  next step, or a job a minute inside its limit, fails on a loaded runner. Leave
  room, and poll for a condition instead of sleeping a fixed time.
- **A tool's first run, every run.** A test that gives a tool a new home each
  run makes it do its first-run work each time. The .NET SDK's first run, under
  the installed-package proof's isolated home, changes the machine: on Windows
  it appends to the persistent user `PATH` and creates a development
  certificate. It also ran when `dotnet --version` crashed as it exited
  (0xC0000005) on windows-node's `test:installed`, once, on December 31. The
  proof now turns those steps off, as .NET extraction does (`FIRST_RUN` in
  dotnet-support). Watch whether the crash comes back.
- **A budget measured on a warm cache.** Only main saves the Rust caches, and
  GitHub evicts the least recently used once the repository passes 10 GB. On
  January 1 the windows-build cache was evicted, and 8 of 24 pull request builds
  in windows-integration stopped at the step's 25 minutes. Set a step's budget
  from its cold time too.
