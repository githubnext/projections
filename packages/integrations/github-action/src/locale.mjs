// The compare command's `locale` input: the language a pull request's images, recordings and pages are worded and
// formatted in, passed to the CLI's `show` as `--locale`. Empty words them in English.

/** A BCP 47 locale tag's shape: a language, then subtags. The CLI checks the tag itself. */
const localeTag = /^[A-Za-z]{2,3}(?:-[A-Za-z0-9]{1,8})*$/u

/** The `locale` input, as `--locale` takes it; undefined when it's empty. */
export function localeInput(text) {
  const value = String(text ?? '').trim()
  if (!value) return undefined
  if (!localeTag.test(value)) throw new Error(`locale is a BCP 47 locale tag, such as de or pt-BR, not ${JSON.stringify(value)}`)
  return value
}

/** Whether a CLI run refused `--locale`, as a CLI from before it does. */
export function predatesLocale(result) {
  return result.status === 2 && /unexpected argument '--locale'/u.test(String(result.stderr ?? ''))
}

/**
 * The `--locale` that `show` draws in, from the `locale` input (`localeInput`), until a CLI refuses it: `drawing` runs
 * `run` with a run's `options` and `--locale`, and, when the CLI refuses it (`predatesLocale`), calls `onRefused` and
 * runs them again without it, as every later run is.
 */
export function showLocale(text, {onRefused}) {
  const locale = localeInput(text)
  let given = locale !== undefined
  return {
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
