// GitHub's theme for pages GitHub itself shows, such as a pull request's Artifacts tab: the built-in theme `github`
// (built-in-themes.ts), whose seed the app theme (app-theme.ts) derives the rest from, with GitHub's corner radii.

import type {ColorMode, ThemeTokenName} from '@githubnext/projections-renderer-sdk/protocol'
import {builtInThemeTokens} from './theme-choice.js'

/** Renderer theme token overrides for GitHub's theme in `colorMode`: the built-in theme `github`'s. */
export function githubThemeTokens(colorMode: ColorMode): Partial<Record<ThemeTokenName, string>> {
  return builtInThemeTokens('github', colorMode)
}
