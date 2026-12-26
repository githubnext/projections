import type * as Pipeline from './pipeline.ts'
import {evidence, enumDeclaration} from '@githubnext/projections-typescript-support/api'
import type {Api, Declaration, Member} from './api.ts'
import {omitted, signatureOrigins, strippedDeclaration, stripsInternal} from './internal.ts'
import {publishedApi, variantIds} from './internal-program.ts'
import {reboundData} from './internal-facts.ts'
import {memberKey} from './printed-syntax.ts'

/** A merged value can disappear without its type. An enum merged with a namespace is an object, not enum syntax. */
function mergedSurface(api: Api, drawn: Declaration): boolean {
  const {checker, symbol} = drawn.exported
  const compiler = api.analysis.compiler
  const nodes = symbol.declarations ?? []
  if (nodes.length < 2 || !stripsInternal(api, checker)) return false
  if (nodes.some(node => strippedDeclaration(api, checker, node))) return true
  if (nodes.some(compiler.isModuleDeclaration) && nodes.some(compiler.isEnumDeclaration)) {
    return nodes.filter(compiler.isEnumDeclaration).some(node => node.members.some(member => strippedDeclaration(api, checker, member)))
  }
  return false
}

/** Private constructors have no drawn member to replace. Only consider ones the compiler strips. */
function privateConstructor(api: Api, parent: Declaration): boolean {
  const ts = api.analysis.compiler
  const {checker, symbol, typeOnly} = parent.exported
  if (typeOnly || !(symbol.flags & ts.SymbolFlags.Class)) return false
  return signatureOrigins(api, parent, 'constructor', undefined).some(
    node =>
      node &&
      ts.isConstructorDeclaration(node) &&
      !!(ts.getCombinedModifierFlags(node) & ts.ModifierFlags.Private) &&
      strippedDeclaration(api, checker, node),
  )
}

/** A removed declaration may expose a different inherited index or constructor, or leave part of an overload group. */
function changedGroup(api: Api, member: Member): boolean {
  const parent = api.declaration(member.parent)
  if (!parent || !stripsInternal(api, parent.exported.checker)) return false
  if (member.symbol) {
    // Either side of an override can disappear: the winning property or a property in the expanded base.
    const {checker, symbol} = parent.exported
    const removed = member.symbol.declarations?.some(node => strippedDeclaration(api, checker, node))
    const name = member.symbol.name
    for (const base of parent.description.declared.getBaseTypes() ?? []) {
      const property = checker.getPropertyOfType(base, name)
      if (property && (removed || property.declarations?.some(node => strippedDeclaration(api, checker, node)))) return true
    }
    return (
      !!removed &&
      !!member.symbol.declarations?.some(
        node => !symbol.declarations?.some(declaration => declaration === node.parent) && strippedDeclaration(api, checker, node),
      )
    )
  }
  const origins = signatureOrigins(api, parent, memberKey(member), member.entity.label)
  return origins.some(node => node !== undefined && strippedDeclaration(api, parent.exported.checker, node))
}

/** Copy facts only. Keep extension annotations and source locations from the original program. */
function copySurface(api: Api, drawn: Declaration, published: Declaration): void {
  const {entity, exported} = drawn
  entity.kind = published.entity.kind
  entity.data = reboundData(entity.data, published.entity.data)
  const kept = omitted(api, exported.checker, exported.declaration)
    ? exported.symbol.declarations?.find(node => !omitted(api, exported.checker, node))
    : exported.declaration
  if (!kept) return
  // Emit adds "declare" to ordinary enums. Keep the authored modifiers, not the twin's.
  const ts = api.analysis.compiler
  if (ts.isEnumDeclaration(kept) && published.exported.symbol.declarations?.every(ts.isEnumDeclaration)) {
    const signature = enumDeclaration(
      exported.checker,
      exported.symbol,
      exported.name,
      node => !strippedDeclaration(api, exported.checker, node),
    )
    entity.data.signature = exported.typeOnly ? `type ${signature}` : signature
  }
  entity.evidence = evidence(api.analysis.project, kept)
  api.draw({
    ...drawn,
    exported: {...exported, declaration: kept, ...(published.description.isType ? {typeOnly: true} : {})},
    description: {...drawn.description, isType: published.description.isType},
  })
}

/** Rebind only groups where simply deleting a declaration would lose the surviving surface. */
export function rebindInternal(
  api: Api,
  {exportsOf, declare, drawMembers}: Pick<typeof Pipeline, 'exportsOf' | 'declare' | 'drawMembers'>,
): Set<string> {
  const merged = api.declarations().filter(d => mergedSurface(api, d))
  const mergedIds = new Set(merged.map(d => d.entity.id))
  const groups = api.members().filter(m => mergedIds.has(m.parent) || changedGroup(api, m))
  const implicit = new Set(
    api
      .declarations()
      .filter(d => privateConstructor(api, d))
      .map(d => d.entity.id),
  )
  const ids = new Set([...implicit, ...merged.map(d => d.entity.id), ...groups.map(m => m.parent)])
  for (const id of variantIds(api)) ids.add(id)
  const rebound = new Set<string>()
  if (!ids.size) return rebound
  const targets = api.declarations().filter(d => ids.has(d.entity.id))
  const published = publishedApi(api, new Set(api.exports.filter(item => ids.has(item.id)).map(item => item.checker)))
  const surfaces = new Map<string, string>()
  for (const item of exportsOf(published)) {
    if (
      !ids.has(item.id) ||
      !item.symbol?.declarations?.[0] ||
      !api.exports.some(original => original.id === item.id && original.entry === item.entry)
    ) {
      continue
    }
    const reported = item.entry === api.declaration(item.id)?.exported.entry
    declare(published, {...item, reported}, surfaces)
    if (reported && published.declaration(item.id)?.description.structured) drawMembers(published, item.id)
  }
  for (const drawn of targets) {
    const replacement = published.declaration(drawn.entity.id)
    if (replacement) copySurface(api, drawn, replacement)
  }
  const members = new Map(published.members().map(({entity}) => [entity.id, entity]))
  for (const {entity, parent, symbol} of groups) {
    if (!published.has(parent)) continue
    const replacement = members.get(entity.id)
    if (!replacement) api.remove(entity.id)
    else {
      entity.data = reboundData(entity.data, replacement.data)
      // A hidden override no longer owns either the printed member or its source location.
      const drawn = api.declaration(parent)
      if (drawn && symbol?.declarations?.every(node => strippedDeclaration(api, drawn.exported.checker, node))) {
        for (const base of drawn.description.declared.getBaseTypes() ?? []) {
          const inherited = drawn.exported.checker.getPropertyOfType(base, symbol.name)
          const source = inherited?.declarations?.find(node => !omitted(api, drawn.exported.checker, node))
          if (!source) continue
          entity.evidence = evidence(api.analysis.project, source)
          api.remove(entity.id)
          api.member(parent, entity, inherited)
          break
        }
      }
      rebound.add(entity.id)
    }
  }
  for (const {entity, parent} of published.members()) {
    if (!implicit.has(parent) || entity.label !== 'constructor' || rebound.has(entity.id)) continue
    const drawn = api.declaration(parent)
    if (!drawn) continue
    api.member(parent, {...entity, evidence: drawn.entity.evidence ?? []}, undefined)
    rebound.add(entity.id)
  }
  return rebound
}
