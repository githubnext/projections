// The CLI arguments that extract the commit the job checked out: the project command's alone (collect.mjs), kept
// out of lib.mjs so no other command loads them. No dependencies.

/**
 * The CLI arguments for a subject, as argv (never a shell string): every projection of the commit the job checked
 * out, extracted in place (`--in-place`), so extractors read what the job installed and built, and, with `sarif`, its
 * structural verification written there as SARIF. `trust` passes `--trust`, for a CLI from before 0.17 when the
 * workflow still sets `trust: true` (`legacyTrust`).
 */
export function cliArguments(subject, {output, sarif, trust = false}) {
  return [
    'show',
    '--all',
    subject.revision,
    '--json',
    '--output',
    output,
    ...(trust ? ['--trust'] : []),
    '--in-place',
    ...(sarif ? ['--sarif', sarif] : []),
  ]
}
