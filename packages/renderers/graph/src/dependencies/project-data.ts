import type {Entity} from '@githubnext/projections-schemas'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import {fieldLines, type FieldLine} from '@githubnext/projections-renderer-kit'
import {isRootEntity} from './kinds.js'

/** A root's fields that say where it is or what it is, not something about it that changes. */
const placement = ['path', 'workspaceMember']

/**
 * What changed about a workspace member or project itself, as the diff's value-change lines on its card: the
 * toolchain its manifest or lockfile pins (Bundler's `ruby` and `bundler`, Go's `go` and `toolchain`, a package's
 * `engines`, Elixir's `elixir`), its platforms, tools and the like, each the old value struck through before the new
 * one. A package's own version change is its status; its card says nothing more.
 */
export function rootChanges(row: EntityChange<Entity>): FieldLine[] | undefined {
  const entity = row.after ?? row.before
  if (!entity || !isRootEntity(entity)) return undefined
  const lines = fieldLines(row, {exclude: placement})
  return lines.length ? lines : undefined
}
