import type {Entity, Relationship} from '@githubnext/projections-schemas'
import type {EntityChange} from '@githubnext/projections-renderer-sdk/presentation'
import {isNeighbourGroup} from '@githubnext/projections-renderer-kit'

/** Row ID prefix of a summary card standing for the transitive packages a visible package pulls in. */
export const transitivePrefix = 'transitive:'
export const transitiveEdgePrefix = 'transitive-edge:'

/**
 * Entity kinds that start a dependency graph besides workspace members: NuGet projects and their target frameworks,
 * and Swift packages' targets and products.
 */
const rootKinds = new Set(['project', 'target-framework', 'target', 'product'])
/** NuGet's `resolved` relationships record target membership of every package, not a dependency. */
export const membershipKinds = new Set(['resolved'])

/**
 * A relationship that says only that a root needs a package, not that it declares it: Go's `// indirect`
 * requirements, and locked packages nothing declared pulls in. Its package is no direct dependency, so it collapses
 * into the root's summary card like any other transitive package.
 */
export function isIndirect(relationship: Relationship | undefined): boolean {
  return relationship?.data?.indirect === true
}

export const sideOf = <T>(row: EntityChange<T>): T => (row.after ?? row.before)!

export function isRootEntity(entity: Entity): boolean {
  return entity.data?.workspaceMember === true || rootKinds.has(entity.kind)
}

/**
 * The kind a card names: `workspace` for workspace members (npm, pnpm, Yarn
 * and Cargo), `package` for installed packages; other kinds as extracted.
 */
export function displayKind(entity: Entity): string {
  if (entity.data?.workspaceMember === true) return 'workspace'
  return entity.kind === 'external-package' ? 'package' : entity.kind
}

export const displayed = (row: EntityChange<Entity>): EntityChange<Entity> => {
  // A neighbour group's label names its members' kind as the kit read it: an installed package's is `package` here.
  const label = (entity: Entity) =>
    isNeighbourGroup(entity.id) && entity.kind === 'external-package'
      ? entity.label.replace(/ external (packages?)$/u, ' $1')
      : entity.label
  const show = (entity: Entity | undefined) =>
    entity && (displayKind(entity) === entity.kind ? entity : {...entity, kind: displayKind(entity), label: label(entity)})
  const before = show(row.before),
    after = show(row.after)
  return {...row, ...(before ? {before} : {}), ...(after ? {after} : {})}
}

export function isTransitiveSummary(id: string): boolean {
  return id.startsWith(transitivePrefix)
}

/** The row whose transitive packages a summary card stands for. */
export function summaryOwner(id: string): string {
  return id.slice(transitivePrefix.length)
}

/**
 * The compact summary rule: a summary card that counts no change (an unchanged one) is drawn compact, as one quiet line
 * (`GraphCanvasProps.compact`), and says what it counts as `31 transitive packages`, open or closed, having no kind line
 * to say it. A changed one (added, removed or modified) keeps its full card, whose status band says how it changed.
 */
export function isCompactSummary(row: Pick<EntityChange<Entity>, 'id' | 'status'>): boolean {
  return isTransitiveSummary(row.id) && row.status === 'unchanged'
}

/** Whether a summary card collapses its expanded owner's packages rather than showing them. */
export function isCollapseCard(entity: Entity): boolean {
  return entity.data?.expanded === true
}

/**
 * The subject icon before a card's kind word: `package` for an installed package (and a summary card of transitive
 * ones), `module` for a workspace member, project or project reference: the repository's own code. Other kinds draw
 * none.
 */
export function kindIcon(entity: Entity): 'package' | 'module' | undefined {
  const kind = displayKind(entity)
  if (kind === 'package' || kind === 'transitive') return 'package'
  if (kind === 'workspace' || kind === 'project' || kind === 'project-reference') return 'module'
  return undefined
}
