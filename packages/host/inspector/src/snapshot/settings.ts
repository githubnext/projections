import {parseThemeChoiceText, type ComparisonMode, type ThemeChoice} from '@githubnext/projections-host'
import type {RendererFocus} from '@githubnext/projections-renderer-sdk/protocol'
import {snapshotFrameSettings, type SnapshotFrameSettings} from './frame-settings.js'
import {snapshotPlaybackSettings, type SnapshotPlaybackSettings} from './playback-settings.js'
import {maxCustomRendererBase} from '../constants.js'

/**
 * `?view=snapshot`: the chrome-free page `projections snapshot` captures. It
 * presents the document the CLI serves (`GET /api/document`) through the host's
 * stage at a fixed mode, progress and theme, and sets
 * `<html data-projections-snapshot>` to `ready` once every pane has
 * acknowledged painting what was asked and fonts are loaded, or to `failed`
 * with `data-projections-snapshot-error`.
 */
export interface SnapshotSettings extends SnapshotFrameSettings, SnapshotPlaybackSettings {
  /** The color mode it is drawn in (`color-mode`). */
  colorMode: 'light' | 'dark'
  /** The BCP 47 locale it is drawn in (`locale`, `--locale`); omitted, the browser's. */
  locale?: string
  /** The theme it is drawn in (`theme`): a built-in theme's name or a seed; omitted, Projections' own, `projector`. */
  theme?: ThemeChoice
  /** Explicitly requested; omitted, animated when the renderer has it, else its default. */
  mode?: SnapshotMode
  /** Explicitly requested animated transition progress, 0 (before) to 1 (after); omitted, 1. */
  progress?: number
  /** The revision (a commit or `working-tree`) whose custom renderer bundle the server supplies. */
  definition?: string
  /** The custom renderer needs trust that wasn't granted. */
  withheld: boolean
  /** Where the renderers open their view (`--focus`, `--entity`, `--fit`); omitted, their own choice. */
  focus?: RendererFocus
  /**
   * `all` (`--focus all`): a comparison shows everything rather than the Changes scope, whatever the definition's
   * `presentation.changesOnly`; omitted, the scope a comparison opens on.
   */
  scope?: 'all'
  /** A comparison's commit subjects (`before-subject`, `after-subject`), which the CLI reads from the repository. */
  subjects?: {before?: string; after?: string}
}
export type SnapshotMode = Extract<ComparisonMode, 'animated' | 'side-by-side' | 'diff'>

const modes: ReadonlySet<SnapshotMode> = new Set(['animated', 'side-by-side', 'diff'])

/** Reads the snapshot settings from the page's query string, rejecting anything unexpected. */
export function snapshotSettings(search: string): SnapshotSettings {
  const query = new URLSearchParams(search)
  const colorMode = query.get('color-mode') ?? 'light'
  if (colorMode !== 'light' && colorMode !== 'dark') throw new Error(`Unknown snapshot color mode ${colorMode}`)
  const themeText = query.get('theme')
  const chosen = themeText === null ? undefined : parseThemeChoiceText(themeText)
  if (chosen?.error !== undefined) throw new Error(`The snapshot theme isn't one: ${chosen.error}`)
  const locale = snapshotLocale(query.get('locale'))
  const framing = snapshotFrameSettings(query)
  const mode = query.get('mode') ?? undefined
  if (mode !== undefined && !modes.has(mode as SnapshotMode)) throw new Error(`Unknown snapshot mode ${mode}`)
  const progressText = query.get('progress')
  const progress = progressText === null ? undefined : Number(progressText)
  if (progress !== undefined && (progressText === '' || !Number.isFinite(progress) || progress < 0 || progress > 1)) {
    throw new Error('Snapshot progress must be between 0 and 1')
  }
  const definition = query.get('definition') ?? undefined
  if (definition !== undefined && definition !== 'working-tree' && !/^(?:[0-9a-f]{40}|[0-9a-f]{64})$/u.test(definition)) {
    throw new Error('The snapshot definition revision must be a full commit or working-tree')
  }
  const on = query.get('focus') ?? undefined
  if (on !== undefined && on !== 'changes' && on !== 'all') throw new Error(`Unknown snapshot focus ${on}`)
  const entity = query.get('entity') ?? undefined
  if (entity !== undefined && !entity) throw new Error('The snapshot entity must be a selection ID')
  const fit = query.get('fit') === '1'
  const scope = query.get('scope') ?? undefined
  if (scope !== undefined && scope !== 'all') throw new Error(`Unknown snapshot scope ${scope}`)
  const focus: RendererFocus = {...(on ? {on} : {}), ...(entity !== undefined ? {id: entity} : {}), ...(fit ? {fit} : {})}
  const subject = (side: 'before' | 'after') => {
    const text = query.get(`${side}-subject`)
    return text ? {[side]: text} : {}
  }
  const subjects = {...subject('before'), ...subject('after')}
  return {
    colorMode,
    ...(chosen?.choice ? {theme: chosen.choice} : {}),
    ...(locale ? {locale} : {}),
    ...framing,
    withheld: query.get('withheld') === '1',
    ...(Object.keys(focus).length ? {focus} : {}),
    ...(scope ? {scope} : {}),
    ...(progress === undefined ? {} : {progress}),
    ...snapshotPlaybackSettings(query),
    ...(mode ? {mode: mode as SnapshotMode} : {}),
    ...(definition ? {definition} : {}),
    ...(Object.keys(subjects).length ? {subjects} : {}),
  }
}

/** The snapshot's locale (`locale`), as `Intl` writes its tag; omitted, none. */
function snapshotLocale(text: string | null): string | undefined {
  if (text === null) return undefined
  try {
    return Intl.getCanonicalLocales(text)[0]
  } catch {
    throw new Error(`The snapshot locale isn't a BCP 47 locale tag: ${text}`)
  }
}

/**
 * The same-origin custom renderer prefix from a `GET /api/renderers` response,
 * `/custom-renderers/<capability>/`, or undefined when the server serves none.
 */
export function customRendererPrefix(value: unknown, origin: string): string | undefined {
  const base = (value as {customRendererBase?: unknown} | null)?.customRendererBase
  if (base === undefined || base === null) return undefined
  if (typeof base !== 'string' || base.length > maxCustomRendererBase) {
    throw new Error('The runner returned an invalid custom renderer base')
  }
  const url = new URL(base, origin)
  if (url.origin !== new URL(origin).origin || url.search || url.hash || !url.pathname.endsWith('/')) {
    throw new Error('The custom renderer base must be a same-origin directory')
  }
  return url.href
}
