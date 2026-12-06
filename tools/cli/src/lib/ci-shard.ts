// A CI shard of a Playwright suite whose heavy tests sit together. Playwright's --shard gives each shard a contiguous
// run of the suite's tests in file order, counting the tests that skip themselves at run time as work: the renderer
// harness's first third holds the renderers' own specs, nearly all of which run on WebKit, and its last two thirds the
// harness's, many of which skip outside desktop Chromium, so its first macOS WebKit shard ran 661 tests to the others'
// 270 and 212. Here each file's tests are dealt in turn to the shards, in an order fixed by a hash of their titles, so
// every file divides evenly between them and a pattern of skipped tests in a file (the built-in checks run a part per
// project in turn) doesn't land on one shard. `tools/scripts/ci-shard.mjs` writes one shard's tests as a Playwright
// --test-list.
import {createHash} from 'node:crypto'

/** A test of a project, as Playwright's --test-list names it: its file (from the config's rootDir) and title path. */
export interface ListedTest {
  project: string
  file: string
  titles: string[]
}

/** The parts of a Playwright JSON report (`playwright test --list --reporter=json`) that name its tests. */
export interface JsonReportSuite {
  title: string
  file?: string
  specs?: {title: string; file: string; tests: {projectName: string}[]}[]
  suites?: JsonReportSuite[]
}

/** The tests a Playwright JSON report lists, in its order. A file's top-level suite is titled with its path. */
export function listedTests(report: {suites?: JsonReportSuite[]}): ListedTest[] {
  const tests: ListedTest[] = []
  const walk = (suite: JsonReportSuite, titles: string[]) => {
    for (const spec of suite.specs ?? []) {
      for (const test of spec.tests) tests.push({project: test.projectName, file: spec.file, titles: [...titles, spec.title]})
    }
    // An anonymous describe adds no title, as in Playwright's own title paths.
    for (const child of suite.suites ?? []) walk(child, child.title ? [...titles, child.title] : titles)
  }
  for (const file of report.suites ?? []) walk(file, [])
  return tests
}

/** `current/total`, as Playwright's --shard takes it. */
export function parseShard(shard: string): {current: number; total: number} {
  const match = /^(\d+)\/(\d+)$/u.exec(shard)
  const current = Number(match?.[1])
  const total = Number(match?.[2])
  if (!match || current < 1 || current > total) throw new Error(`A shard is current/total, from 1/N to N/N: ${shard}`)
  return {current, total}
}

const key = (test: ListedTest) =>
  createHash('sha1')
    .update([test.project, test.file, ...test.titles].join('\u001E'))
    .digest('hex')

/** Shard `current` of `total`: each file's tests, in their hash order, dealt in turn from where the last file's left off. */
export function interleave(tests: readonly ListedTest[], {current, total}: {current: number; total: number}): ListedTest[] {
  const files = Map.groupBy(tests, test => test.file)
  const dealt = [...files.values()].flatMap(group =>
    group.map(test => ({test, key: key(test)})).toSorted((a, b) => a.key.localeCompare(b.key)),
  )
  return dealt.filter((_, index) => index % total === current - 1).map(({test}) => test)
}

/** A --test-list line naming one test. Playwright splits the line at `›` and trims each part, so no title may hold one. */
export function testListLine(test: ListedTest): string {
  for (const title of test.titles) {
    if (!title || title.includes('›') || title.trim() !== title) {
      throw new Error(
        `A --test-list can't name ${JSON.stringify(title)} in ${test.file}: it is empty, holds a ›, or starts or ends with a space`,
      )
    }
  }
  return [`[${test.project}]`, test.file, ...test.titles].join(' › ')
}
