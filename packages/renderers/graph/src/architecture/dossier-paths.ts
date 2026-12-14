// The cards a `reaches` relationship's path names (see `pathCards`), as `go-request-flows`' boundary reach names them.
import type {Entity} from '@githubnext/projections-schemas'
import {compareIds} from '@githubnext/projections-renderer-kit'

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value)
const strings = (value: unknown): string[] => (Array.isArray(value) ? value.filter((item): item is string => typeof item === 'string') : [])

/**
 * The name a component's package goes by in a path: the last segment of its container's import path (`data.importPath`)
 * or label (`internal/orders` is `orders`).
 */
export function packageName(container: Entity | undefined): string | undefined {
  const named = isRecord(container?.data) && typeof container.data.importPath === 'string' ? container.data.importPath : container?.label
  return named?.split('/').at(-1)
}

/**
 * The names a path may give a function: as its card is labelled (`Place`, `Orders.Place`), or, outside any type, after
 * its package, as `go-request-flows`' boundary reach names one (`orders.Place`).
 */
const pathNames = (name: string, inPackage: string | undefined) =>
  inPackage && !name.includes('.') ? [name, `${inPackage}.${name}`] : [name]

/**
 * The one callee a package-qualified name (`handlers.Place`) can mean when its package goes by another name than its
 * directory's (`internal/api`): the only callee labelled `Place` outside any type. None when two are.
 */
function unqualified(name: string, callees: readonly string[], entities: ReadonlyMap<string, Entity>): string | undefined {
  const dot = name.indexOf('.')
  if (dot < 0) return undefined
  const bare = name.slice(dot + 1)
  const found = callees.filter(id => entities.get(id)?.label === bare && !bare.includes('.'))
  return found.length === 1 ? found[0] : undefined
}

/**
 * The cards a `reaches` relationship's `data.path` names, from its entry point to the component that crosses into the
 * boundary (`via`): each name is a step to a callee it names, or, for the entry point's own label or a function its card
 * folds in (`data.folds`), no step. A function is named by its label or, outside any type, after its package
 * (`pathNames`), its own package's name, never another's, or by the one callee its bare name can mean
 * (`unqualified`). A path any of whose names can't be followed names none.
 */
export function pathCards(
  entry: string,
  path: readonly string[],
  entities: ReadonlyMap<string, Entity>,
  forward: ReadonlyMap<string, readonly string[]>,
  packageOf: (id: string) => string | undefined,
): string[] | undefined {
  const names = (id: string) => pathNames(entities.get(id)?.label ?? id, packageOf(id))
  const cards = [entry]
  for (const [index, name] of path.entries()) {
    const current = cards.at(-1) ?? entry
    const entity = entities.get(current)
    if (index === 0 && names(entry).includes(name)) continue
    const callees = forward.get(current) ?? []
    const next = callees.filter(id => names(id).includes(name)).toSorted(compareIds)[0] ?? unqualified(name, callees, entities)
    if (next !== undefined) {
      cards.push(next)
    } else {
      const folds = strings(isRecord(entity?.data) ? entity.data.folds : undefined)
      const bare = name.slice(name.indexOf('.') + 1)
      const folded = (fold: string) => pathNames(fold, packageOf(current)).includes(name) || (fold === bare && !fold.includes('.'))
      if (!folds.some(folded)) return undefined
    }
  }
  return cards
}
