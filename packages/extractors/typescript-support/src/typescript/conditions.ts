// How `package.json` `exports` conditions divide a subpath into entries, as TypeScript resolves them.
// The Rust statement of these rules (`src/manifest`), which `projections explore` calls, runs the same cases
// (conformance/).

import {rules} from './rules.js'

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value)

/**
 * Whether a condition chooses a module format or its types rather than an environment: these don't label an entry.
 * The rest (`react-server`, `node`, `browser`, `development`) name environments that can see a different module.
 */
const format = (condition: string): boolean =>
  rules.conditions.format.includes(condition) || condition.startsWith(rules.conditions.versionedTypesPrefix)

/** Targets a subpath reaches under some environment conditions (none for its default). */
export interface Branch {
  conditions: string[]
  targets: string[]
}

/** Conditions TypeScript always matches. */
const always = (condition: string): boolean => rules.conditions.always.includes(condition)

/**
 * Whether a target always resolves, ending TypeScript's search there: a path, `null` (which excludes the subpath),
 * a list with such an entry, or a condition object whose `types` or `default` does. A condition object without one
 * can match nothing, and the search falls through to the keys after it.
 */
function total(value: unknown): boolean {
  if (typeof value === 'string' || value === null) return true
  if (Array.isArray(value)) return value.some(total)
  return isRecord(value) && Object.entries(value).some(([key, item]) => always(key) && total(item))
}

/**
 * The targets each set of environment conditions reaches, preferring `types` among the format conditions where a
 * condition object names one that always resolves. TypeScript stops at the first matching key whose target resolves,
 * so a condition after a `types` or `default` that always resolves is never reached and adds nothing.
 */
export function branches(value: unknown, conditions: string[] = []): Branch[] {
  if (typeof value === 'string') return [{conditions, targets: [value]}]
  if (Array.isArray(value)) return value.flatMap(item => branches(item, conditions))
  if (!isRecord(value)) return []
  const keys = Object.entries(value)
  const last = keys.findIndex(([key, item]) => always(key) && total(item))
  const reachable = last === -1 ? keys : keys.slice(0, last + 1)
  const types = reachable.find(([key, item]) => key === rules.conditions.preferred && total(item))
  const formats = types
    ? branches(types[1], conditions)
    : reachable.filter(([key]) => format(key)).flatMap(([, item]) => branches(item, conditions))
  const environments = reachable.filter(([key]) => !format(key)).flatMap(([key, item]) => branches(item, [...conditions, key]))
  return [...formats, ...environments]
}

/** The sources one set of environment conditions reaches for a subpath. */
export interface Surface {
  conditions: string[]
  sources: Set<string>
}

const same = (one: Set<string>, other: Set<string>): boolean => one.size === other.size && [...one].every(file => other.has(file))

const encloses = (outer: Surface, inner: Surface): boolean =>
  outer.conditions.length < inner.conditions.length && outer.conditions.every((condition, index) => inner.conditions[index] === condition)

/**
 * The entries a subpath's surfaces (fewest conditions first) form, as labels and their sources. When every surface
 * reaches the same sources they are the subpath's one entry. Otherwise a surface whose sources differ from those of
 * the surfaces enclosing it (or the default) is its own entry, labelled with its conditions: `./query (react-server)`.
 */
export function labelled(subpath: string, surfaces: Surface[]): [string, Set<string>][] {
  const [first] = surfaces
  if (first && surfaces.every(surface => same(surface.sources, first.sources))) return [[subpath, first.sources]]
  return surfaces
    .filter(surface => !surfaces.some(other => encloses(other, surface) && same(other.sources, surface.sources)))
    .map(surface => [surface.conditions.length ? `${subpath} (${surface.conditions.join(', ')})` : subpath, surface.sources])
}
