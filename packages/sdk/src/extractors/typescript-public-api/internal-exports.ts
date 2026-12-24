// The export statements a program with `stripInternal` leaves out: an entry point's `/** @internal */ export { Foo }`,
// `export * as ns from …` or `export * from …` is no part of its declaration file, so what it alone exports isn't the
// package's API, however the declaration it reaches is marked (see `internal.ts`).
import {route} from './internal-path.ts'
import {entrySource, resolve, hasRuntimeSurface} from '@githubnext/projections-typescript-support/api'
import type {Api, Export} from './api.ts'
import {strippedInternal, stripsInternal} from './internal.ts'

export function partitionExports(api: Api): {kept: Export[]; stripped: Export[]} {
  const kept: Export[] = []
  const stripped: Export[] = []
  for (const item of api.exports) {
    const survivor = survivingExport(api, item)
    if (survivor) {
      kept.push(survivor)
    }
    if (item !== survivor) stripped.push(item)
  }
  return {kept, stripped}
}

/** Whether no public route to this export survives. */
export function strippedExport(api: Api, item: Export): boolean {
  return survivingExport(api, item) === undefined
}

/** An internal named export may have shadowed a different public symbol of the same name. */
export function survivingExport(api: Api, item: Export): Export | undefined {
  const {checker, entry, name} = item
  if (!stripsInternal(api, checker)) return item
  const {source} = entrySource(api.analysis.project, entry)
  const module = checker.getSymbolAtLocation(source)
  const alias = module && checker.getExportsOfModule(module).find(candidate => candidate.name === name)
  if (!alias) return strippedInternal(api, checker, item.symbol) ? undefined : item
  const winner = route(api, checker, source, alias, new Map())
  if (!winner) return undefined
  const symbol = resolve(checker, winner.alias)
  if (!symbol) return item
  const typeOnly = winner.typeOnly && hasRuntimeSurface(symbol)
  if (symbol === item.symbol && typeOnly === Boolean(item.typeOnly)) return item
  return {...item, symbol, typeOnly, declaration: symbol.valueDeclaration ?? symbol.declarations?.[0]}
}

/**
 * The exports `api` reports now that weren't drawn: those that report a declaration only since the stripped exports
 * left (`before`, the kept exports as they were), and those sharing an ID the stripped ones `removed` were drawn under.
 */
export function newReporters(api: Api, before: readonly Export[], removed: ReadonlySet<string>): Export[] {
  return api.exports.filter((item, index) => {
    const reportsNow = !before[index]?.reported || removed.has(item.id)
    return reportsNow && item.reported && !api.has(item.id)
  })
}
