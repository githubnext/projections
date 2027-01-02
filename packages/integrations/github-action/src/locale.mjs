// The compare command's `locale` input: the language a pull request's images, recordings and pages are worded and
// formatted in, passed to the CLI's `show` as `--locale`. Empty draws the images in English and leaves each page to
// its reader's language, as before.

/** A language of two or three letters, as the CLI's `--locale` takes one. */
const shortLanguage = /^[A-Za-z]{2,3}(?:-|$)/u
/** A transformed-content extension (`-t-`), which names a language of its own and which the CLI doesn't take. */
const transformed = /-t(?:-|$)/iu
/** Where a tag's private use starts (`-x-`): what follows is its own, never an extension. */
const privateUse = /-x(?:-|$)/iu

/**
 * Whether `value` is a locale tag the CLI's `--locale` takes: one `Intl.Locale` takes (each subtag well formed), with
 * a language of two or three letters and no `-t-` extension.
 */
function isLocale(value) {
  try {
    Intl.getCanonicalLocales(value)
  } catch {
    return false
  }
  return shortLanguage.test(value) && !transformed.test(value.split(privateUse)[0])
}

/** The `locale` input, as `--locale` takes it; undefined when it's empty. */
export function localeInput(text) {
  const value = String(text ?? '').trim()
  if (!value) return undefined
  if (!isLocale(value)) throw new Error(`locale is a BCP 47 locale tag, such as de or pt-BR, not ${JSON.stringify(value)}`)
  return value
}

/** Whether `value` is a locale tag the `locale` input takes (`localeInput`), as it is. */
export function takesLocale(value) {
  return typeof value === 'string' && isLocale(value)
}

/**
 * The `--locale` that `show` draws in, from the `locale` input (`localeInput`): `drawing` runs `run` with a run's
 * `options` and `--locale`. A CLI from before it (it lacks `locale`, `capabilities.mjs`) is never given one: the first
 * run calls `onRefused`, and every run draws as with no locale. `locale` is the locale it draws in: undefined without
 * one, or with such a CLI.
 * @param {string | undefined} text
 * @param {ReadonlySet<string>} capabilities
 * @param {{onRefused: () => void}} handlers
 */
export function showLocale(text, capabilities, {onRefused}) {
  const locale = localeInput(text)
  let given = locale !== undefined
  return {
    get locale() {
      return given && capabilities.has('locale') ? locale : undefined
    },
    drawing(options, run) {
      if (given && !capabilities.has('locale')) {
        given = false
        onRefused()
      }
      return run(given ? [...options, '--locale', locale] : options)
    },
  }
}
