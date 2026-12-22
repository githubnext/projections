// The browser jobs of a CI plan (ci-plan.ts): the affected suites in the shards .github/ci-rules.json gives them, and,
// for a change to some renderers alone, the renderer harness without the other renderers' tests.

export interface BrowserJob {
  /** The job's name in the checks list, after `browser`. */
  name: string
  /** A workspace directory, or `rest`: every other affected browser suite in one job. */
  suite: string
  project: string
  shard: string
  /** A Playwright --grep-invert: the other renderers' tests, left out. */
  grepInvert: string
  /** With `rest`, the suites it leaves out (comma-separated). */
  except: string
  /** The browsers it runs in: `chromium`, or empty for every one its suites test. */
  browsers: string
}

/** Shards per Playwright project (`''` for a suite run without one), by suite. */
export type Layout = Record<string, Record<string, number>>

/**
 * Matches renderers' own specs (by their path) and the harness tests whose title starts with one of their names or
 * scenario keys (`graph: …`, `graph/service-platform: …`), which exercise only that renderer. Inverted, it leaves those
 * out and keeps every other test, including those that span renderers (`graph diffs at 1440px` also draws
 * dependency-injection's scenarios).
 */
export function rendererGrep(renderers: readonly string[]): string {
  const names = renderers.join('|')
  return `(^|[\\s/])(${names})/browser/|\\.spec\\.ts (${names})[/:]`
}

interface Narrow {
  suite: string
  kept: string[]
  others: readonly string[]
  /** Projects that test only some members, by the members they test: left out unless one is kept. */
  projects?: Readonly<Record<string, readonly string[]>>
  /** Members whose tests are most of the suite's: keeping one keeps every shard (`narrowShards`). */
  full?: readonly string[]
}

/**
 * How many shards a narrowed project runs in: one per kept member, up to the full layout's, since a member's tests
 * fit one job; every shard when it keeps a member whose tests are most of the suite's (`full`: the harness's `graph`,
 * whose own tests outgrow one job's time limit).
 */
function narrowShards(count: number, filter: Narrow): number {
  if (filter.kept.some(member => filter.full?.includes(member))) return count
  return Math.min(count, filter.kept.length)
}

function shards(suite: string, projects: Record<string, number>, filter: Narrow | undefined, browsers: string): BrowserJob[] {
  return Object.entries(projects).flatMap(([project, count]) => {
    const tests = filter?.projects?.[project]
    if (filter && tests && !tests.some(member => filter.kept.includes(member))) return []
    const total = filter ? narrowShards(count, filter) : count
    return Array.from({length: total}, (_, index) => {
      const shard = total > 1 ? `${index + 1}/${total}` : ''
      const label = [suite, project, shard].filter(Boolean).join(', ')
      return {
        name: filter ? `${label} (${filter.kept.join(', ')})` : label,
        suite,
        project,
        shard,
        grepInvert: filter ? rendererGrep(filter.others) : '',
        except: '',
        browsers,
      }
    })
  })
}

/**
 * The jobs for the affected suites. `narrow`, when set, leaves the other renderers' tests out of its suite: one job per
 * project for one kept renderer, as many shards as kept renderers (up to the full layout's) for more, and the full
 * layout for one whose tests are most of the suite's (`narrowShards`). `browsers` (`chromium`) limits the Linux jobs to
 * those browsers; macOS runs WebKit, as Safari.
 */
export function browserJobs(
  all: readonly string[],
  affected: ReadonlySet<string>,
  layouts: {linux: Layout; macos: Layout},
  narrow: Narrow | undefined,
  browsers = '',
): {linux: BrowserJob[]; macos: BrowserJob[]} {
  const jobs = (layout: Layout, only: string) =>
    Object.entries(layout)
      .filter(([suite]) => affected.has(suite))
      .flatMap(([suite, projects]) => shards(suite, projects, suite === narrow?.suite ? narrow : undefined, only))
  const rest = all.filter(suite => !(suite in layouts.linux))
  const restAffected = rest.filter(suite => affected.has(suite))
  const except = [...Object.keys(layouts.linux), ...rest.filter(suite => !affected.has(suite))]
  const restJob: BrowserJob = {
    name: 'rest',
    suite: 'rest',
    project: '',
    shard: '',
    grepInvert: '',
    except: except.join(','),
    browsers,
  }
  return {linux: [...jobs(layouts.linux, browsers), ...(restAffected.length ? [restJob] : [])], macos: jobs(layouts.macos, '')}
}
