// The revision check-built-ins compares the pending ratchet with.
import {readFileSync} from 'node:fs'

/** The events whose run checks a change against the branch it targets rather than the commit it follows. */
const targetingEvents = new Set(['pull_request', 'pull_request_target', 'merge_group'])

/** A commit that doesn't exist: a push event's `before` when the push created the branch. */
const noCommit = /^0+$/u

/** The commit a push moved its branch from, from the event payload at `GITHUB_EVENT_PATH`, if it names one. */
function pushedFrom(environment, readEvent) {
  if (!environment.GITHUB_EVENT_PATH) return ''
  let before
  try {
    before = JSON.parse(readEvent(environment.GITHUB_EVENT_PATH)).before
  } catch {
    return ''
  }
  return typeof before === 'string' && !noCommit.test(before) ? before : ''
}

/**
 * The revision to compare the ratchet with: `--base`, else the merge base with origin/main, else the first parent (a
 * merge commit's, as CI checks out a pull request). CI's shallow checkouts have neither, so there it fetches one:
 *
 * - for a pull request (or merge queue), the base branch's tip, and the list may only shrink from what it holds;
 * - for anything else, such as a push to main, the commit the run follows: the push's `before`, else HEAD's parent.
 *   Never the branch's live tip, which may already hold a later merge that shrank the list, making this commit's
 *   older list look like an addition.
 *
 * `readEvent` reads the event payload's file.
 */
export function baseRevision(git, argv, environment, readEvent = path => readFileSync(path, 'utf8')) {
  const given = argv.indexOf('--base')
  if (given >= 0) return argv[given + 1]
  const head = git('rev-parse', 'HEAD')
  const mergeBase = git('merge-base', 'HEAD', 'origin/main')
  if (mergeBase.ok && mergeBase.output !== head.output) return mergeBase.output
  const first = git('rev-parse', '--verify', '--quiet', 'HEAD^')
  if (first.ok) return first.output
  if (!environment.CI) return ''
  if (environment.GITHUB_EVENT_NAME && !targetingEvents.has(environment.GITHUB_EVENT_NAME)) {
    const before = pushedFrom(environment, readEvent)
    if (before) {
      const fetched = git('fetch', '--no-tags', '--depth=1', 'origin', before)
      const commit = git('rev-parse', '--verify', '--quiet', `${before}^{commit}`)
      return fetched.ok && commit.ok ? commit.output : ''
    }
    if (!head.ok) return ''
    const fetched = git('fetch', '--no-tags', '--depth=2', 'origin', head.output)
    const parent = git('rev-parse', '--verify', '--quiet', 'HEAD^')
    return fetched.ok && parent.ok ? parent.output : ''
  }
  const branch = environment.GITHUB_BASE_REF || 'main'
  const fetched = git('fetch', '--no-tags', '--depth=1', 'origin', branch)
  const tip = git('rev-parse', '--verify', '--quiet', 'FETCH_HEAD')
  return fetched.ok && tip.ok ? tip.output : ''
}
