// The theme seed an exported page takes (`projections show|compare --html FILE --theme SEED`): the one the CLI wrote
// into it, and the one in its URL's `?theme=`, as the viewer's link carries one, so one published file can take the
// colors of each site that links to it.
import {parseThemeSeedText, type ThemeSeed} from '@githubnext/projections-host'

/** The seed the page takes, and why a seed in its URL was ignored, when one was. */
export interface ExportThemeSeed {
  seed?: ThemeSeed
  ignored?: string
}

/**
 * The page's seed: its URL's (`search`, the page's `location.search`) over the one written into it, mode by mode, so a
 * color mode the URL's seed leaves out keeps the written seed's. A seed in the URL that isn't valid is ignored whole,
 * and the page keeps the seed it was written with.
 */
export function exportThemeSeed(written: ThemeSeed | undefined, search: string): ExportThemeSeed {
  const text = new URLSearchParams(search).get('theme')
  const linked = text === null ? undefined : parseThemeSeedText(text)
  const seed = {...written, ...linked?.seed}
  return {
    ...(seed.light || seed.dark ? {seed} : {}),
    ...(linked?.error === undefined ? {} : {ignored: linked.error}),
  }
}
