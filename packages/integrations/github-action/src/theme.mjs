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

/** What a CLI from before themes for images lists after refusing a `--theme` value. */
const oldThemeValues = '[possible values: light, dark]'

/**
 * Whether a CLI run refused `theme` as `--theme`'s value because it predates themes for images: it took only color
 * modes there, split at commas, so it names only a seed's first comma-separated piece, and lists the two it takes. A
 * CLI that takes themes and refuses this one (an unknown name, a seed that isn't valid) says why instead, and that
 * refusal stands.
 */
export function predatesImageThemes(result, theme) {
  const refused = theme.split(',')[0]
  const stderr = String(result.stderr ?? '')
  return result.status === 2 && stderr.includes(`invalid value '${refused}' for '--theme`) && stderr.includes(oldThemeValues)
}

/**
 * The `--theme` that `show` draws in, from the `theme` input (`themeInput`), until a CLI refuses it: `drawing` runs
 * `run` with a run's `options` and `--theme` when they draw something a theme colors (`drawsInTheme`), and, when the
 * CLI refuses it (`predatesImageThemes`), calls `onRefused` and runs them again without it, as every later run is.
 */
export function showTheme(text, {onRefused}) {
  const theme = themeInput(text)
  let given = theme !== undefined
  return {
    async drawing(options, run) {
      const themed = given && drawsInTheme(options) ? ['--theme', theme] : []
      const result = await run([...options, ...themed])
      if (!themed.length || !predatesImageThemes(result, theme)) return result
      given = false
      onRefused()
      return run(options)
    },
  }
}
