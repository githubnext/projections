// Which workflow events the Action projects on, and the deprecated `trust` input. No dependencies; Node 20 or later.

/**
 * Whether a workflow sets the `trust` input (`INPUT_TRUST`) to anything but its default, `false`: deprecated and
 * ignored (deprecations: action-trust-input).
 * @param {string | undefined} value
 */
export function trustInputSet(value) {
  return Boolean(value) && value !== 'false'
}
/** What the log says, once, when a workflow sets the deprecated `trust` input (deprecations: action-trust-input). */
export const trustInputWarning =
  "::warning title=Deprecated input trust::Projections runs your projections' code as a test runner runs tests; " +
  '`trust` is no longer needed. The Action ignores it: remove it from the step.'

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
