// Syntax first, where an export whose target didn't resolve comes from, kept apart from the name it's exported by. Its
// ID is the public name (`Client`), but what it stands for is the name it asks a module for (`Original` in
// `export {Original as Client} from './generated.js'`), the module, the entry point that reaches it (a format
// condition's target) and whether it's exported as a type alone: each is recorded, so changing one is a change, and
// the deepest re-export along the way decides which entry point reports it, as its declaration would once it resolves.
import path from 'node:path'
import type * as TypeScript from 'typescript'
import {native, slash, textOrder, type Json} from '@githubnext/projections-typescript-support/api'
import {ANALYSIS} from './analysis.ts'
import type {Api, Export} from './api.ts'

/** The contract fact (in `contract.native`) listing where an export that didn't resolve comes from (syntax first). */
export const ORIGINS_FACT = 'origins'

/** Where an export that didn't resolve comes from: the deepest re-export along its way, which names the module. */
export interface Origin {
  /** The entry point that reaches it, from the repository's root: a format condition's target tells two apart. */
  readonly entry: string
  /** The file that names the module, from the repository's root. */
  readonly file: string
  /** The module it names (`./generated.js`), if it names one. */
  readonly module?: string
  /** The name it asks the module for (`Original`, `default`, `*`), whatever the export renames it to. */
  readonly name: string
  /** Whether any re-export along the way exports it as a type alone. */
  readonly typeOnly: boolean
}

/**
 * The re-exports and imports an export goes through, from the entry point's own to the deepest one whose target
 * didn't resolve.
 */
export function hops(ts: typeof TypeScript, checker: TypeScript.TypeChecker, site: TypeScript.Declaration): TypeScript.Declaration[] {
  const name = ts.getNameOfDeclaration(site)
  const found: TypeScript.Declaration[] = [site]
  const seen = new Set<TypeScript.Symbol>()
  let current = name ? checker.getSymbolAtLocation(name) : undefined
  while (current && current.flags & ts.SymbolFlags.Alias && !seen.has(current)) {
    seen.add(current)
    const next = checker.getImmediateAliasedSymbol(current)
    const [declaration] = next?.declarations ?? []
    if (!next || !declaration || !(next.flags & ts.SymbolFlags.Alias)) break
    found.push(declaration)
    current = next
  }
  return found
}

/**
 * Syntax first, for an export whose target didn't resolve, the deepest re-export it goes through, recorded as
 * `unresolvedAt`, and what that asks for (`unresolvedKey`); nothing for one that resolved, or when reading checked.
 */
export function unresolvedSite(
  api: Api,
  checker: TypeScript.TypeChecker,
  resolved: TypeScript.Symbol | undefined,
  site: TypeScript.Declaration | undefined,
): {unresolvedAt?: TypeScript.Declaration; unresolvedKey?: string} {
  if (api.analysis.mode !== ANALYSIS.syntaxFirst || !site || (resolved?.declarations?.length ?? 0) > 0) return {}
  const ts = api.analysis.compiler
  const deepest = hops(ts, checker, site).at(-1)
  if (!deepest) return {}
  // What it asks for, as one key: the module (a relative one by its path) and the name in it.
  const module = moduleSpecifier(ts, deepest)
  const file = deepest.getSourceFile().fileName
  const where = module?.startsWith('.') ? path.resolve(path.dirname(file), module) : module
  return {unresolvedAt: deepest, ...(where === undefined ? {} : {unresolvedKey: `${where}\0${requestedName(ts, deepest, '')}`})}
}

/** The module an import or export around `site` names (`'./generated'`), if any. */
export function moduleSpecifier(ts: typeof TypeScript, site: TypeScript.Node): string | undefined {
  let node = site
  while (!ts.isSourceFile(node)) {
    if (ts.isImportEqualsDeclaration(node) && ts.isExternalModuleReference(node.moduleReference)) {
      const {expression} = node.moduleReference
      return ts.isStringLiteral(expression) ? expression.text : undefined
    }
    if ((ts.isExportDeclaration(node) || ts.isImportDeclaration(node)) && node.moduleSpecifier) {
      return ts.isStringLiteral(node.moduleSpecifier) ? node.moduleSpecifier.text : undefined
    }
    node = node.parent
  }
  return undefined
}

/** The name a re-export or import asks its module for: `Original` in `{Original as Client}`, `default`, `*`. */
function requestedName(ts: typeof TypeScript, declaration: TypeScript.Declaration, exported: string): string {
  if (ts.isExportSpecifier(declaration) || ts.isImportSpecifier(declaration)) return (declaration.propertyName ?? declaration.name).text
  if (ts.isImportClause(declaration)) return 'default'
  if (ts.isNamespaceImport(declaration) || ts.isNamespaceExport(declaration)) return '*'
  if (ts.isImportEqualsDeclaration(declaration)) return 'export='
  else return exported
}

/** Where an export that didn't resolve, exported at `site`, comes from. */
export function originOf(api: Api, item: Export, site: TypeScript.Declaration): Origin {
  const ts = api.analysis.compiler
  const way = hops(ts, item.checker, site)
  const deepest = way.at(-1) ?? site
  const relative = (file: string): string => slash(path.relative(api.analysis.project.root, native(file)))
  const module = moduleSpecifier(ts, deepest)
  return {
    entry: relative(item.entry.file),
    file: relative(deepest.getSourceFile().fileName),
    ...(module === undefined ? {} : {module}),
    name: requestedName(ts, deepest, item.name),
    typeOnly: Boolean(item.typeOnly) || way.some(hop => ts.isTypeOnlyImportOrExportDeclaration(hop)),
  }
}

/** What an origin is marked with: the name it asks its module for (`import("./generated.js").Original`). */
export const originMark = (origin: Origin): string =>
  origin.module === undefined ? origin.name : `import(${JSON.stringify(origin.module)}).${origin.name}`

/** `known` with `origin` added, each once, in a stable order, as the fact records them. */
export function withOrigin(known: Json | undefined, origin: Origin): Json {
  const all = new Map<string, Json>()
  for (const item of Array.isArray(known) ? known : []) all.set(JSON.stringify(item), item)
  const {entry, file, module, name, typeOnly} = origin
  const recorded: Json = {entry, file, ...(module === undefined ? {} : {module}), name, typeOnly}
  all.set(JSON.stringify(recorded), recorded)
  return [...all].toSorted(([a], [b]) => textOrder(a, b)).map(([, item]) => item)
}
