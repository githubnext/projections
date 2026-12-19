// The theme handshake: an embedding page's light or dark mode and, optionally, its colors by design token names such as
// `fgColor-default`, mapped onto a theme seed (theme-seed.ts), from which the app theme derives every renderer token.
// Only colors are taken, each one `parseColor` reads (`#rgb`, `#rrggbb(aa)`, `rgb()`, `rgba()`), and never as CSS text:
// the app theme parses them and writes colors of its own.
import type {ColorMode} from '@githubnext/projections-renderer-sdk/protocol'
import {parseColor} from '../color.js'
import {parseThemeSeed, type ThemeSeedColors} from '../theme-seed.js'

/**
 * The token names the theme reads, by the theme seed color each sets (with or without a leading `--`, as CSS variables
 * name them). Others are ignored, so an embedder may send its whole palette.
 */
export const embeddingThemeTokens = {
  'bgColor-default': 'background',
  'fgColor-default': 'text',
  'fgColor-muted': 'muted',
  'borderColor-default': 'border',
  'fgColor-accent': 'accent',
  'focus-outlineColor': 'focus',
} as const satisfies Readonly<Record<string, keyof ThemeSeedColors>>

type ThemeTokenName = keyof typeof embeddingThemeTokens

/** The theme an embedding page asks for: its color mode and, when it sent its background, its colors. */
export interface EmbeddingTheme {
  colorMode: ColorMode
  colors?: ThemeSeedColors
}

const isThemeToken = (name: string): name is ThemeTokenName => Object.hasOwn(embeddingThemeTokens, name)

/**
 * The theme a `theme` message asks for, or `undefined` when a token the theme reads isn't a color (the whole message is
 * refused, never half applied). Without `bgColor-default` there is no seed, so only the color mode changes.
 */
export function embeddingTheme(colorMode: ColorMode, tokens: Readonly<Record<string, string>> = {}): EmbeddingTheme | undefined {
  const colors: Partial<Record<keyof ThemeSeedColors, string>> = {}
  for (const [given, value] of Object.entries(tokens)) {
    const name = given.startsWith('--') ? given.slice(2) : given
    if (!isThemeToken(name)) continue
    if (!parseColor(value)) return undefined
    colors[embeddingThemeTokens[name]] = value.trim()
  }
  if (colors.background === undefined) return {colorMode}
  const checked = parseThemeSeed({[colorMode]: colors})
  const seeded = checked.seed?.[colorMode]
  return seeded ? {colorMode, colors: seeded} : undefined
}
