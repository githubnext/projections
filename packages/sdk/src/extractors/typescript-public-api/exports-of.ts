// The exports stage's reading: every name the entry points export, and which entry reports each declaration.
import {
  entryModule,
  entrySource,
  exportedSymbols,
  hasRuntimeSurface,
  id,
  isTypeOnlyExport,
  resolve,
  wildcardReporters,
} from '@githubnext/projections-typescript-support/api'
import {NAMESPACE, type Api, type Export} from './api.ts'
import {unresolvedStars} from './syntax-first-exports.ts'
import {unresolvedSite} from './syntax-first-origins.ts'

/** An export's entity ID: its package, public subpath and exported name. */
export function exportId(pkg: string, subpath: string, name: string): string {
  return id(NAMESPACE, pkg, subpath, name)
}

/**
 * Every name the entry points export, in their order, with the symbols spelled by name in signatures (`api.exported`
 * and `api.qualified`), which they set, and the entry points that export any (`api.listed`).
 */
export function exportsOf(api: Api): Export[] {
  const {project} = api.analysis
  const {exported, qualified, names} = exportedSymbols(project, api.entries)
  api.exported = exported
  api.qualified = qualified
  api.names = names
  const found = api.entries.flatMap(entry => {
    const {checker} = entrySource(project, entry)
    const module = entryModule(project, entry)
    const aliases = checker.getExportsOfModule(module)
    const stars = unresolvedStars(api, entry, checker, module)
    if (aliases.length || stars.length) api.listed.add(entry)
    return [
      ...stars,
      ...aliases.map((alias): Omit<Export, 'reported'> => {
        const symbol = resolve(checker, alias)
        const typeOnly = hasRuntimeSurface(symbol) && isTypeOnlyExport(checker, module, alias.name)
        const site = alias.declarations?.[0]
        return {
          entry,
          name: alias.name,
          id: exportId(entry.pkg.name, entry.subpath, alias.name),
          checker,
          symbol,
          declaration: symbol?.valueDeclaration ?? symbol?.declarations?.[0],
          ...(typeOnly ? {typeOnly: true} : {}),
          ...(site ? {site} : {}),
          ...unresolvedSite(api, checker, symbol, site),
        }
      }),
    ]
  })
  return reporting(found)
}

/**
 * `found`, each export with whether its entry reports it among them alone (`Export.reported`): an export a stage left out
 * reports nothing, so the declaration it reported is reported by another that it kept.
 */
export function reporting(found: readonly Omit<Export, 'reported'>[]): Export[] {
  // An export that didn't resolve is reported as its deepest re-export would be: as its declaration is once it resolves.
  // Re-exports of the same name from the same module that didn't resolve are one declaration, as they are once it does.
  const canonical = new Map<string, NonNullable<Export['unresolvedAt']>>()
  const unread = (item: Omit<Export, 'reported'>) => {
    const {unresolvedAt: at, unresolvedKey: key} = item
    if (at === undefined || key === undefined) return at
    const first = canonical.get(key) ?? at
    canonical.set(key, first)
    return first
  }
  const reporter = (item: Omit<Export, 'reported'>) => item.declaration ?? unread(item)
  const reports = wildcardReporters(found.map(item => ({...item, declaration: reporter(item)})))
  return found.map(item => {
    const declaration = reporter(item)
    return {...item, reported: declaration === undefined || reports(item.entry, item.name, declaration, item.typeOnly)}
  })
}
