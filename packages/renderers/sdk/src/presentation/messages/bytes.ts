// `:kit:bytes`: a byte count for people, its number in the message's locale and its unit a symbol (`KiB`, `MiB`) or the
// language's word for bytes, as the Engine's `:kit:bytes` says it in English.
import {getLocaleDir, type MessageFunction} from 'messageformat/functions'
import {kibibyte, mebibyte, mebibyteDecimals, nounLocale} from '../../constants.js'
import {numberOf} from './values.js'

/** Digits grouped only from five (`1023 KiB`, `10,240 MiB`), as the Engine's English groups them. */
const grouping = {useGrouping: 'min2'} as const

/** `count` in `locale` with `decimals` decimals, a half rounded to even (`1.25` is `1.2`), as the Engine rounds it. */
function inLocale(count: number, locale: string, decimals: number): string {
  const digits = {minimumFractionDigits: decimals, maximumFractionDigits: decimals, roundingMode: 'halfEven'} as const
  return new Intl.NumberFormat(locale, {...grouping, ...digits}).format(count)
}

/** `count` in `locale` with `decimals` decimals, then the unit symbol `unit`. */
function inUnit(count: number, unit: string, locale: string, decimals: number): string {
  return `${inLocale(count, locale, decimals)} ${unit}`
}

/**
 * `count` bytes in `locale`'s words for them (`Intl.NumberFormat`'s `byte` unit, `2 octets`). English says `bytes` for
 * every count (`1 bytes`), as the SDKs' messages say the count of bytes beside it (`limit of 1 bytes (1 bytes)`).
 */
function inBytes(count: number, locale: string): string {
  if (new Intl.Locale(locale).language === nounLocale) return `${inLocale(count, locale, 0)} bytes`
  else return new Intl.NumberFormat(locale, {...grouping, style: 'unit', unit: 'byte', unitDisplay: 'long'}).format(count)
}

/**
 * `bytes` as `:kit:bytes` says it in `locale`: whole mebibytes (`64 MiB`), else mebibytes to one decimal (`1.5 MiB`),
 * from one mebibyte; whole kibibytes, rounded down (`812 KiB`), from one kibibyte; else bytes in the language's words
 * (`96 bytes`, `inBytes`).
 */
function bytesText(bytes: number, locale: string): string {
  if (bytes >= mebibyte && bytes % mebibyte === 0) return inUnit(bytes / mebibyte, 'MiB', locale, 0)
  else if (bytes >= mebibyte) return inUnit(bytes / mebibyte, 'MiB', locale, mebibyteDecimals)
  else if (bytes >= kibibyte) return inUnit(Math.floor(bytes / kibibyte), 'KiB', locale, 0)
  else return inBytes(bytes, locale)
}

/**
 * `:kit:bytes`: a whole number of bytes for people (`bytesText`), in the message's locale. It takes no options, and says
 * nothing of a value that isn't a number.
 */
export const bytes: MessageFunction<string> = (context, _options, input) => {
  const locale = context.locales[0] ?? nounLocale
  const count = numberOf(input)
  const text = count === undefined ? '' : bytesText(count, locale)
  const dir = getLocaleDir(locale)
  const known = dir === 'auto' ? {} : {dir}
  return {
    type: 'kit:bytes',
    dir,
    toParts: () => [{type: 'kit:bytes', locale, value: text, ...known}],
    toString: () => text,
    valueOf: () => count,
  }
}
