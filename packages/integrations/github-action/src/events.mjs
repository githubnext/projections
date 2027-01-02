// Which workflow events the Action projects on, and the deprecated `trust` input. No dependencies; Node 20 or later.

/**
 * Whether a workflow sets the `trust` input (`INPUT_TRUST`) to anything but its default, `false`: deprecated, and
 * ignored except by `legacyTrust` (deprecations: action-trust-input).
 * @param {string | undefined} value
 */
export function trustInputSet(value) {
  return Boolean(value) && value !== 'false'
}
/** What the log says, once, when a workflow sets the deprecated `trust` input (deprecations: action-trust-input). */
export const trustInputWarning =
  "::warning title=Deprecated input trust::Projections runs your projections' code as a test runner runs tests; " +
  '`trust` is no longer needed. The Action ignores it, except that trust: true still passes --trust to a CLI from ' +
  'before 0.17 that version or cli-path pins: remove it from the step.'

/**
 * Events whose job has the base repository's token and secrets while a pull request set it off, so it may check out
 * that pull request's code: `pull_request_target`, a `workflow_run` after a pull request's run, and an `issue_comment`
 * on a pull request. As their host, the Action doesn't run a pull request's code with them, so it projects nothing there,
 * whatever commit the job checked out, even the base's own: a push run projects those.
 */
export const baseRepositoryEvents = new Set(['pull_request_target', 'workflow_run', 'issue_comment'])

/**
 * Why the Action won't project on `eventName`, or `undefined` when it may: only `pull_request` and `push` have an
 * artifact subject, and an event in `baseRepositoryEvents` gets its own reason, pointing to `pull_request`.
 * @param {string | undefined} eventName
 */
export function refusedEvent(eventName) {
  if (eventName === 'pull_request' || eventName === 'push') return undefined
  if (baseRepositoryEvents.has(eventName ?? '')) {
    return (
      `Projections doesn't run on ${eventName}: that job has the base repository's token and secrets, so the Action ` +
      'projects nothing there, whatever commit the job checked out. Run Projections on pull_request instead, as you run ' +
      "the pull request's tests: read-only permissions, no secrets and persist-credentials: false " +
      '(docs/setup/ci.md#pull-requests).'
    )
  }
  return `Projections runs on pull_request and push events, not ${eventName}.`
}

/** The first CLI release that runs projections' code without `--trust`, as the Action does since. */
export const testRunnerRelease = '0.17.0'

/** A CLI's `--version` line: `projections <major>.<minor>.<patch>`, with an optional pre-release and build. */
const versionLine = /^projections (\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z.-]+))?(?:\+[0-9A-Za-z.-]+)?$/u

/**
 * Whether to pass `--trust` to the CLI whose `--version` printed `text`, when the workflow set the deprecated `trust`
 * input to `true` (`requested`): only then, and only to a CLI before `testRunnerRelease`, which runs projections' code
 * only with it, such as one a `version` or `cli-path` pins. So a pinned CLI runs what it ran before the input was
 * deprecated. A pre-release of `testRunnerRelease` counts as that release, and a development build (`-dev.`, built
 * from a checkout, such as `build-from-source`) as current. A version it can't read counts as current too: no flag.
 * Without `requested`, the version doesn't matter. `note` says why, for the log, when the version decided it.
 * @param {string | undefined} text
 * @param {boolean} requested
 * @returns {{trust: boolean, note?: string}}
 */
export function legacyTrust(text, requested) {
  if (!requested) return {trust: false}
  const line = (text ?? '').trim()
  const match = versionLine.exec(line)
  if (!match) {
    return {
      trust: false,
      note: `Can't read the CLI's version from ${JSON.stringify(line)}, so the Action treats it as ${testRunnerRelease} or later and passes no --trust.`,
    }
  }
  const [, ...threshold] = versionLine.exec(`projections ${testRunnerRelease}`) ?? []
  const older = compareCores(match.slice(1, 4), threshold.slice(0, 3)) < 0
  if (older && match[4]?.startsWith('dev.')) {
    return {trust: false, note: `The CLI, ${line}, is a development build, so the Action treats it as current and passes no --trust.`}
  } else if (older) {
    return {
      trust: true,
      note: `The CLI, ${line}, predates ${testRunnerRelease}, which runs projections' code without --trust, so with trust: true the Action passes --trust to it.`,
    }
  } else {
    return {trust: false}
  }
}

/** How two `[major, minor, patch]` version cores, as decimal strings, order: negative when `a` is older. */
function compareCores(a, b) {
  for (const [index, part] of a.entries()) {
    const difference = Number(part) - Number(b[index])
    if (difference !== 0) return difference
  }
  return 0
}
