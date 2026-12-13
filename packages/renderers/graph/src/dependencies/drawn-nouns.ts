// The dependency graph's words for the kinds it draws its cards as (`displayKind`), which a card that counts cards of
// one kind says them in: a fold of packages removed together reads `14 packages removed`.
import type {ComparisonModel} from '@githubnext/projections-renderer-kit'
import type {SummaryNoun} from '@githubnext/projections-renderer-sdk/protocol'
import {displayKind, type DrawnKind} from './kinds.js'

/** The graph's own words for the kinds it draws its workspace members and installed packages as. */
export const drawnKindNouns: Readonly<Record<DrawnKind, SummaryNoun>> = {
  workspace: {singular: 'workspace', plural: 'workspaces'},
  package: {singular: 'package', plural: 'packages'},
}

const isDrawnKind = (kind: string): kind is DrawnKind => Object.hasOwn(drawnKindNouns, kind)

/**
 * The words for each kind the graph draws (`displayKind`), given the frame's declared words for each extracted kind
 * (the definition's noun, else the renderer's, as the summary bar counts it; `undefined` where neither declares one). A drawn kind takes the words of the one kind
 * its cards were extracted as, when every card of that kind is drawn as it: an npm workspace's `external-package`s are
 * drawn as packages and counted in the definition's words for them. Where that can't say (a Cargo `package` drawn
 * both as a workspace and as a package, or packages of several kinds), a workspace or package is counted in the
 * graph's own words for it (`drawnKindNouns`), and any other kind in the frame's, if any. Never the words for another kind:
 * the summary bar calls the members of an npm workspace, extracted as `package`, workspaces.
 */
export function drawnNouns(
  model: Pick<ComparisonModel, 'entities'>,
  frame: (kind: string) => SummaryNoun | undefined,
): (kind: string) => SummaryNoun | undefined {
  const extractedAs = new Map<string, Set<string>>()
  const drawnAs = new Map<string, Set<string>>()
  const add = (map: Map<string, Set<string>>, key: string, value: string) => map.set(key, (map.get(key) ?? new Set()).add(value))
  for (const row of model.entities) {
    for (const entity of [row.before, row.after]) {
      if (!entity) continue
      const drawn = displayKind(entity)
      add(extractedAs, drawn, entity.kind)
      add(drawnAs, entity.kind, drawn)
    }
  }
  return kind => {
    const [extracted, ...others] = extractedAs.get(kind) ?? []
    if (extracted !== undefined && others.length === 0 && drawnAs.get(extracted)?.size === 1) return frame(extracted)
    return isDrawnKind(kind) ? drawnKindNouns[kind] : frame(kind)
  }
}
