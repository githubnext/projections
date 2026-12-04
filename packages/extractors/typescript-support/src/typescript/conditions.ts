// How `package.json` `exports` conditions divide a subpath into entries, as TypeScript resolves them.

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value)

/**
 * Whether a condition chooses a module format or its types rather than an environment: these don't label an entry.
 * The rest (`react-server`, `node`, `browser`, `development`) name environments that can see a different module.
 */
const format = (condition: string): boolean =>
  ['import', 'require', 'module', 'module-sync', 'default', 'types'].includes(condition) || condition.startsWith('types@')

/** Targets a subpath reaches under some environment conditions (none for its default). */
export interface Branch {
  conditions: string[]
  targets: string[]
}

/**
 * The targets each set of environment conditions reaches, preferring `types` among the format conditions where a
 * condition object names it. TypeScript stops at the first matching key, so an environment condition after `types`
 * or `default` is never reached and adds nothing.
 */
export function branches(value: unknown, conditions: string[] = []): Branch[] {
  if (typeof value === 'string') return [{conditions, targets: [value]}]
  if (Array.isArray(value)) return value.flatMap(item => branches(item, conditions))
  if (!isRecord(value)) return []
  const keys = Object.entries(value)
  const formats =
    value.types !== undefined
      ? branches(value.types, conditions)
      : keys.filter(([key]) => format(key)).flatMap(([, item]) => branches(item, conditions))
  const last = keys.findIndex(([key]) => key === 'types' || key === 'default')
  const environments = keys
    .slice(0, last === -1 ? undefined : last)
    .filter(([key]) => !format(key))
    .flatMap(([key, item]) => branches(item, [...conditions, key]))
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
