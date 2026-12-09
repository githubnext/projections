// The scope a snapshot opens a comparison on (`snapshotScope`): what `--focus all` and `--entity` ask of it.
import {subjectRows, type ViewSubject} from '@githubnext/projections-host'
import {changeContext} from '@githubnext/projections-renderer-sdk/presentation'
import type {SnapshotSettings} from './settings.js'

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
