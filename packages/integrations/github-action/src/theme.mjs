// The compare command's `theme` input: the theme a pull request's images, recordings and viewers are drawn in
// (docs/concepts/themes.md), passed to the CLI's `show` as `--theme`, `github` by default, so a comment's images look
// like the page they sit on. Empty draws them in Projections' own theme.

/** A built-in theme's name, as the CLI's registry spells them. */
const themeName = /^[a-z0-9][a-z0-9-]*$/u

/**
 * The `theme` input: a built-in theme's name, or a theme seed's JSON made compact, as `--theme` takes it; undefined
 * when it's empty. Never a file: the CLI runs outside any repository. The CLI checks that a name is a built-in theme's
 * and that a seed's colors are colors.
 */
export function themeInput(text) {
  const value = String(text ?? '').trim()
  if (!value) return undefined
  if (value.startsWith('{')) {
    try {
      return JSON.stringify(JSON.parse(value))
    } catch {
      throw new Error(`theme holds a theme seed that isn't JSON: ${JSON.stringify(value)}`)
    }
  }
  if (!themeName.test(value)) {
    throw new Error(`theme names a built-in theme, such as github or projector, or holds a theme seed's JSON, not ${JSON.stringify(value)}`)
  }
  return value
}

/** Whether `show` was asked to draw something a theme colors: an image, a recording or a viewer. */
export function drawsInTheme(options) {
  return options.some(option => option === '--png' || option === '--apng' || option === '--html')
}

/**
 * The `--theme` that `show` draws in, from the `theme` input (`themeInput`): `drawing` runs `run` with a run's
 * `options` and `--theme` when they draw something a theme colors (`drawsInTheme`). A CLI from before themes for images
 * (it lacks `image-themes`, `capabilities.mjs`) is never given one: the first run that would have been calls
 * `onRefused`, and every run draws in Projections' own theme.
 * @param {string | undefined} text
 * @param {ReadonlySet<string>} capabilities
 * @param {{onRefused: () => void}} handlers
 */
export function showTheme(text, capabilities, {onRefused}) {
  const theme = themeInput(text)
  let given = theme !== undefined
  return {
    drawing(options, run) {
      if (given && drawsInTheme(options) && !capabilities.has('image-themes')) {
        given = false
        onRefused()
      }
      return run([...options, ...(given && drawsInTheme(options) ? ['--theme', theme] : [])])
    },
  }
}
