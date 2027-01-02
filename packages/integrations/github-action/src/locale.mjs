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

/** Whether a CLI run refused `--locale`, as a CLI from before it does. */
export function predatesLocale(result) {
  return result.status === 2 && /unexpected argument '--locale'/u.test(String(result.stderr ?? ''))
}

/**
 * The `--locale` that `show` draws in, from the `locale` input (`localeInput`), until a CLI refuses it: `drawing` runs
 * `run` with a run's `options` and `--locale`, and, when the CLI refuses it (`predatesLocale`), calls `onRefused` and
 * runs them again without it, as every later run is. `locale` is the locale it draws in: undefined without one, or once
 * the CLI refused it.
 */
export function showLocale(text, {onRefused}) {
  const locale = localeInput(text)
  let given = locale !== undefined
  return {
    get locale() {
      return given ? locale : undefined
    },
    async drawing(options, run) {
      if (!given) return run(options)
      const result = await run([...options, '--locale', locale])
      if (!predatesLocale(result)) return result
      given = false
      onRefused()
      return run(options)
    },
  }
}
