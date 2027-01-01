/** Whether `value` is absent or a BCP 47 locale tag `Intl` takes: the locale a page was written in (`--locale`). */
export function absentOrLocale(value: unknown): boolean {
  if (value === undefined) return true
  else if (typeof value !== 'string') return false
  try {
    return Intl.getCanonicalLocales(value).length === 1
  } catch {
    return false
  }
}

/** The page data's `locale`, as the page holds it: its tag, else nothing. */
export function writtenLocale(locale: string | undefined): {locale?: string} {
  return locale === undefined ? {} : {locale}
}
