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

/** The `show` options that cap an image's width at `maxWidth` (`maxWidthInput`): none when it's undefined. */
export function maxWidthArguments(maxWidth) {
  return maxWidth ? ['--max-width', maxWidth] : []
}

/**
 * A CLI run, with the error of a CLI from before `--max-width` (which refuses the option before doing anything) said
 * as what to do about the `max-width` input.
 */
export function explainMaxWidth(result) {
  if (result.status !== 2 || !/unexpected argument '--max-width'/u.test(String(result.stderr ?? ''))) return result
  return {
    ...result,
    stderr: "projections: this CLI doesn't know --max-width: install a newer release, or leave the max-width input empty\n",
  }
}
