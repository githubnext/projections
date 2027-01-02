// The `max-width` input of the project and compare commands: the most each image they draw is wide, passed to the
// CLI's `show` as `--max-width`, or nothing at all when it's empty, so the image hugs its content and a CLI from
// before that option draws as it did.

/**
 * The `max-width` input: the most an image's width is, in CSS pixels, as the digits to pass to `--max-width`, or
 * undefined when it's empty, so the image hugs its content. The CLI checks its range.
 */
export function maxWidthInput(text) {
  const value = String(text ?? '').trim()
  if (!value) return undefined
  if (!/^[1-9]\d*$/u.test(value)) {
    throw new Error(`max-width must be a positive whole number of CSS pixels, not ${JSON.stringify(value)}`)
  }
  return value
}

/** What a run that can't cap an image's width (`sized`) fails with: what to do about the `max-width` input. */
const unsized = "projections: this CLI doesn't know --max-width: install a newer release, or leave the max-width input empty\n"

/**
 * `run`, each run capping an image's width at `maxWidth` (`maxWidthInput`) with `--max-width`: unchanged when it's
 * undefined. A CLI from before that option (it lacks `max-width`, `capabilities.mjs`) isn't run: each run fails with
 * what to do about the input.
 * @param {(drawing: string[]) => any} run
 * @param {string | undefined} maxWidth
 * @param {ReadonlySet<string>} capabilities
 */
export function sized(run, maxWidth, capabilities) {
  if (!maxWidth) return run
  if (!capabilities.has('max-width')) return async () => ({status: 2, stdout: '', stderr: unsized, notes: []})
  return drawing => run([...drawing, '--max-width', maxWidth])
}
