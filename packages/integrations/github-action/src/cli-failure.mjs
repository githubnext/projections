// What to show a person for a failed CLI run, for snapshot.mjs and the pull request's render.mjs. No dependencies.

/**
 * What to show a person for a failed CLI run: its own error line, without its prefix, or how its run ended when it
 * printed none. For display alone, never to decide anything (decision 0234): a run that may fail in a way the Action
 * acts on is run with `--json`, and its `projections.error` decides (lib.mjs's `errorReport`).
 */
export function cliFailure(result) {
  const ended = result.status === null && result.signal ? `stopped by ${result.signal}` : `exit status ${result.status}`
  const lines = (result.stderr || ended).trim().split(/\r?\n/u)
  return (lines.findLast(line => /^projections: (?!(?:note|warning): )/u.test(line)) ?? lines.at(-1)).replace(/^projections: /u, '')
}
