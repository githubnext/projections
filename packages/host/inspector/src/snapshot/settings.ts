import {subjectRows, type ComparisonMode, type ViewSubject} from '@githubnext/projections-host'
import {changeContext} from '@githubnext/projections-renderer-sdk/presentation'
import type {RendererFocus} from '@githubnext/projections-renderer-sdk/protocol'
import {snapshotFrameSettings, type SnapshotFrameSettings} from './frame-settings.js'
import {snapshotPlaybackSettings, type SnapshotPlaybackSettings} from './playback-settings.js'

/**
 * `?view=snapshot`: the chrome-free page `projections snapshot` captures. It
 * presents the document the CLI serves (`GET /api/document`) through the host's
 * stage at a fixed mode, progress and theme, and sets
 * `<html data-projections-snapshot>` to `ready` once every pane has
 * acknowledged painting what was asked and fonts are loaded, or to `failed`
 * with `data-projections-snapshot-error`.
 */
export interface SnapshotSettings extends SnapshotFrameSettings, SnapshotPlaybackSettings {
  theme: 'light' | 'dark'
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
  const theme = query.get('theme') ?? 'light'
  if (theme !== 'light' && theme !== 'dark') throw new Error(`Unknown snapshot theme ${theme}`)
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
    theme,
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

/**
 * Whether a snapshot's `--entity` names an item of a comparison the Changes scope leaves out: an unchanged item that
 * no change needs as context, which a renderer laying out only that scope never draws. An ID that names no row (a part
 * a renderer draws inside one) isn't the host's to judge: the renderer opens on what draws it.
 */
export function entityOutsideChanges(settings: Pick<SnapshotSettings, 'focus'>, subject: ViewSubject): boolean {
  const id = settings.focus?.id
  if (id === undefined || subject.mode !== 'comparison') return false
  const rows = subjectRows(subject)
  if (!rows.some(row => row.id === id)) return false
  return !changeContext(rows, subject).shown.has(id)
}

/**
 * The rule for the scope a snapshot opens a comparison on, as `useProjection` options: `--focus all` (`scope: 'all'`)
 * turns the Changes scope off, so a renderer that lays out only what that scope shows draws everything, as the focus
 * alone (which only frames what is drawn) can't. So does `--entity` naming an item the Changes scope leaves out
 * (`entityOutsideChanges`), unless `--focus changes` asks for that scope: the snapshot opens on the item, drawn among
 * everything, as a renderer opens on what draws a requested item rather than on nothing. Otherwise the scope a
 * comparison opens on (the definition's `presentation.changesOnly`, else Changes).
 */
export function snapshotScope(settings: Pick<SnapshotSettings, 'scope' | 'focus'>, subject?: ViewSubject): {changesOnly?: false} {
  if (settings.scope === 'all') return {changesOnly: false}
  const outside = subject !== undefined && settings.focus?.on !== 'changes' && entityOutsideChanges(settings, subject)
  return outside ? {changesOnly: false} : {}
}

/**
 * The same-origin custom renderer prefix from a `GET /api/renderers` response,
 * `/custom-renderers/<capability>/`, or undefined when the server serves none.
 */
export function customRendererPrefix(value: unknown, origin: string): string | undefined {
  const base = (value as {customRendererBase?: unknown} | null)?.customRendererBase
  if (base === undefined || base === null) return undefined
  if (typeof base !== 'string' || base.length > 1024) throw new Error('The runner returned an invalid custom renderer base')
  const url = new URL(base, origin)
  if (url.origin !== new URL(origin).origin || url.search || url.hash || !url.pathname.endsWith('/')) {
    throw new Error('The custom renderer base must be a same-origin directory')
  }
  return url.href
}
