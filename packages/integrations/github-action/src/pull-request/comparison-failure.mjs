// What a failed `projections compare --json` means for the comment: a projection the pull request redefined, shown
// alone, or an error. Read from the CLI's failure report, never from its words (decision 0234). No dependencies.

/**
 * The failure report a CLI run with `--json` printed on stdout when it failed (its `projections.error`'s `error`:
 * `{code, message, part?, …}`), or undefined when it printed none.
 * @param {string | undefined} stdout
 */
export function errorReport(stdout) {
  let document
  try {
    document = JSON.parse(stdout ?? '')
  } catch {
    return undefined
  }
  const report = document?.format === 'projections.error' ? document.error : undefined
  return typeof report?.code === 'string' && typeof report.message === 'string' ? report : undefined
}

/**
 * Whether a comparison failed because the two sides were extracted with different definitions: the CLI's failure
 * `report` (`errorReport`) says `NOT_COMPARABLE` with the part `definition`. A CLI from before that code (it lacks
 * `not-comparable`, capabilities.mjs) doesn't say, so the definition digests the two `sides` record decide: only when
 * both record one, and they differ (`differentDefinitions`). A side that couldn't be read keeps the failure an error.
 * @param {{code: string, part?: string} | undefined} report
 * @param {any[]} sides
 * @param {ReadonlySet<string>} capabilities
 */
export function redefined(report, sides, capabilities) {
  if (capabilities.has('not-comparable')) return report?.code === 'NOT_COMPARABLE' && report.part === 'definition'
  return sides.length === 2 && differentDefinitions(sides[0], sides[1])
}

/** Whether two saved extractions record definition digests, and different ones. */
function differentDefinitions(a, b) {
  const [left, right] = [a?.provenance?.definitionDigest, b?.provenance?.definitionDigest]
  return typeof left === 'string' && typeof right === 'string' && left !== right
}

/**
 * What a failed comparison of `sides` (the two saved documents) makes its projection: `redefined` when its failure
 * report says so (`redefined`), else an `error` with the report's message, or what `describe` shows of a CLI run that
 * printed none.
 * @param {{stdout?: string}} result
 * @param {any[]} sides
 * @param {ReadonlySet<string>} capabilities
 * @param {(result: any) => string} describe
 */
export function failedComparison(result, sides, capabilities, describe) {
  const report = errorReport(result.stdout)
  if (redefined(report, sides, capabilities)) return {status: 'redefined', notable: true}
  else return {status: 'error', notable: true, message: report?.message ?? describe(result)}
}
