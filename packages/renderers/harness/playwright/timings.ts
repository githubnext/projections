// A Playwright reporter that writes each test's duration, for dealing the harness's CI shards by time
// (tools/cli/src/lib/ci-shard.ts). The browser action turns it on for the harness's shards by naming its output file
// in BROWSER_TIMINGS, and uploads the file after every run, so main's runs build up the durations to deal by.
import {writeFileSync} from 'node:fs'
import {relative} from 'node:path'
import type {FullConfig, Reporter, TestCase, TestResult} from '@playwright/test/reporter'

/** One run of one test: as a --test-list line names it (ci-shard.ts's `testListLine`), and how it went. */
export interface Timing {
  test: string
  ms: number
  status: TestResult['status']
  retry: number
}

/**
 * A test's --test-list line, from its title path (the root suite's empty title, the project, the file, then the test's
 * describes and its own title) and the file it's declared in, relative to the config's rootDir: what an anonymous
 * describe adds, an empty title, a line leaves out, and the file's separators are /, as on every platform.
 */
export function timingLine(titlePath: readonly string[], file: string): string {
  const [, project, , ...titles] = titlePath
  return [`[${project}]`, file.replaceAll('\\', '/'), ...titles.filter(Boolean)].join(' › ')
}

export default class TimingsReporter implements Reporter {
  private rootDir = ''
  private readonly timings: Timing[] = []

  onBegin(config: FullConfig): void {
    this.rootDir = config.rootDir
  }

  onTestEnd(test: TestCase, result: TestResult): void {
    const line = timingLine(test.titlePath(), relative(this.rootDir, test.location.file))
    this.timings.push({test: line, ms: result.duration, status: result.status, retry: result.retry})
  }

  onEnd(): void {
    const output = process.env.BROWSER_TIMINGS
    if (output) writeFileSync(output, `${JSON.stringify({timings: this.timings}, null, 1)}\n`)
  }
}
