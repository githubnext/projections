// The theme handshake: an embedding page's light or dark mode and, optionally, its colors by design token names such as
// `fgColor-default`, mapped onto a theme seed (theme-seed.ts), from which the app theme derives every renderer token.
// Only colors are taken, each a single CSS color (`singleColorText`) resolved to sRGB numbers (`themeColor`), and never
// as CSS text: the seed holds the numbers, written as `rgb()`, and the app theme writes colors of its own from them.
import type {ColorMode} from '@githubnext/projections-renderer-sdk/protocol'
import {parseColor, type Rgba} from '../color.js'
import {srgb} from '../app-theme.js'
import {parseThemeSeed, type ThemeSeed} from '../theme-seed.js'
import {cssWideKeywords, themeColorFunctions, themeColorKeys, themeColorRefusals} from './constants.js'
import {isRecord} from './fields.js'
import type {EmbeddingSeed} from './protocol.js'

/**
 * The theme an embedding page asks for (docs/concepts/themes.md): its color mode and, when it sent one, its theme seed.
 */
export interface EmbeddingTheme {
  colorMode: ColorMode
  seed?: ThemeSeed
}

/** Whether a seed mode's key is a color (the rest are font families, kept as written). */
const isColorKey = (key: string) => (themeColorKeys as readonly string[]).includes(key)

/** `color` written from its numbers at their full precision, so the seed derives from exactly the color resolved. */
const colorText = ({r, g, b, a}: Rgba) => (a === 1 ? `rgb(${r} ${g} ${b})` : `rgb(${r} ${g} ${b} / ${a})`)

/**
 * Whether the browser takes `value` as a color, where there is one (`CSS.supports`): `parseColor` reads some text no
 * browser would, such as `rgb(12 34 56 1)` without the `/` before its alpha. Outside a browser, `parseColor` decides.
 */
const cssColor = (doc: Document | undefined, value: string) => {
  const css = doc?.defaultView?.CSS
  return !css || css.supports('color', value)
}

/** One of `themeColorFunctions` around numbers, percentages, keywords and separators: no nested function. */
const colorFunction = new RegExp(`^(?:${themeColorFunctions.join('|')})\\([a-z0-9.%+\\-\\s,/]*\\)$`, 'u')

/**
 * Whether `value` is written as one CSS color: `#` hex, a named color, or one of `themeColorFunctions` with nothing
 * nested in it, and none of `themeColorRefusals` (`var()`, `url()`, `attr()`, `env()`, `calc()`, `currentcolor`) nor a
 * CSS-wide keyword (`inherit`, `initial`, `unset`, `revert`). Whether
 * it is a color the browser knows is the browser's call (`themeColor`).
 */
export function singleColorText(value: string): boolean {
  const text = value.trim().toLowerCase()
  if (themeColorRefusals.some(refused => text.includes(refused))) return false
  if (cssWideKeywords.some(keyword => text === keyword)) return false
  return /^#[0-9a-f]{3,8}$/u.test(text) || /^[a-z]+$/u.test(text) || colorFunction.test(text)
}

/**
 * The color `value` names, as sRGB numbers, or `undefined` when it isn't a single color (`singleColorText`): `#` hex,
 * `rgb()` and `rgba()` parsed here, and any other form the browser supports (`CSS.supports`) painted on a pixel of `doc`
 * and read back, which maps an out-of-gamut color into range. Without a document (outside a browser), only the parsed
 * forms.
 */
export function themeColor(
  value: string,
  doc: Document | undefined = typeof document === 'undefined' ? undefined : document,
): Rgba | undefined {
  if (!singleColorText(value) || !cssColor(doc, value.trim())) return undefined
  const parsed = parseColor(value)
  if (parsed) return parsed
  const resolved = doc && srgb(doc, value.trim())
  return resolved === undefined ? undefined : parseColor(resolved)
}

/**
 * The theme a `theme` message asks for: its color mode, and the theme seed it sent (`seed`), or `undefined` when the
 * seed isn't one (the whole message is refused, never half applied). Each color in it is resolved to numbers
 * (`resolve`, `themeColor` by default) and kept as `rgb()` written from them at full precision, never as the text sent;
 * its font families are kept as written. The seed is then checked as `?theme=`'s is (`parseThemeSeed`).
 */
export function embeddingThemeSeed(
  colorMode: ColorMode,
  seed: EmbeddingSeed,
  resolve: (value: string) => Rgba | undefined = themeColor,
): EmbeddingTheme | undefined {
  const resolved: Record<string, unknown> = {}
  // As the caller may have built it: a mode given as `undefined` is left out, and anything else that isn't an object
  // is passed on for `parseThemeSeed` to refuse.
  for (const [mode, given] of Object.entries(seed) as [string, unknown][]) {
    if (given === undefined) continue
    if (!isRecord(given)) {
      resolved[mode] = given
      continue
    }
    const values: Record<string, unknown> = {}
    // Every key is kept, so `parseThemeSeed` refuses one a seed mode doesn't take rather than it being dropped here.
    for (const [key, value] of Object.entries(given)) {
      if (value === undefined) continue
      if (!isColorKey(key) || typeof value !== 'string') {
        values[key] = value
        continue
      }
      // Each color is resolved as it comes and written out at once, so a resolver that gives the same object again
      // can't change it.
      const color = resolve(value)
      if (!color) return undefined
      values[key] = colorText(color)
    }
    resolved[mode] = values
  }
  const checked = parseThemeSeed(resolved).seed
  return checked ? {colorMode, seed: checked} : undefined
}
