// A kept export's facts as a program with `stripInternal` emits it: what its declaration file leaves out of a class or
// a namespace of types doesn't describe it either (see `internal.ts`).
import type * as TypeScript from 'typescript'
import {describeNamespace, native as nativeName, typesOnlyNamespace, type Json} from '@githubnext/projections-typescript-support/api'
import type {Api, Declaration, Member} from './api.ts'
import {allInternal, strippedInternal, stripsInternal} from './internal.ts'

/**
 * A drawn export's facts as a program with `stripInternal` emits it: a class is nominal (`native.nominalBrand`,
 * `native.staticNominalBrand`) only by the private members its declaration file keeps, and a namespace of types is the
 * exports it keeps. A program without the option leaves it as it is.
 */
export function withoutInternal(api: Api, declaration: Declaration): void {
  const {checker, symbol, declaration: node} = declaration.exported
  if (!stripsInternal(api, checker)) return
  const ts = api.analysis.compiler
  const {entity} = declaration
  const contract = objectOf(entity.data?.contract)
  const native = objectOf(contract.native)
  const kept = (property: TypeScript.Symbol) => keptPrivate(api, checker, property)
  // A brand is left out when false, as the extractor writes one that doesn't hold.
  const lost = new Set<string>()
  if (native.nominalBrand === true && !declaration.description.declared.getProperties().some(kept)) lost.add('nominalBrand')
  if (native.staticNominalBrand === true && !checker.getTypeOfSymbolAtLocation(symbol, node).getProperties().some(kept)) {
    lost.add('staticNominalBrand')
  }
  if (lost.size) {
    const {native: _, ...rest} = contract
    const left = Object.fromEntries(Object.entries(native).filter(([name]) => !lost.has(name)))
    entity.data = {...entity.data, contract: Object.keys(left).length ? {...rest, native: left} : rest}
  }
  if (!typesOnlyNamespace(symbol)) return
  const internal = (member: TypeScript.Symbol) => allInternal(api, checker, member.declarations ?? [])
  const members = checker
    .getExportsOfModule(symbol)
    .map(member => (member.flags & ts.SymbolFlags.Alias ? checker.getAliasedSymbol(member) : member))
  if (!members.some(member => internal(member) || typesOnlyNamespace(member))) return
  const render = api.renderer(declaration.exported.entry)
  const described = render.within(node, () =>
    describeNamespace(checker, render, symbol, declaration.exported.name, ownSources(api), member => !internal(member)),
  )
  entity.data = {...entity.data, signature: described.signature, contract: described.contract}
}

/** Whether a class's property makes it nominal in its declaration file: private, and kept there (`#private` always is). */
function keptPrivate(api: Api, checker: TypeScript.TypeChecker, property: TypeScript.Symbol): boolean {
  const ts = api.analysis.compiler
  const declarations = property.declarations ?? []
  if (declarations.some(declaration => ts.isPrivateIdentifier(ts.getNameOfDeclaration(declaration) ?? declaration))) return true
  const isPrivate = declarations.some(declaration => (ts.getCombinedModifierFlags(declaration) & ts.ModifierFlags.Private) !== 0)
  return isPrivate && !strippedInternal(api, checker, property)
}

/** `value` as an object of facts, or an empty one. */
function objectOf(value: Json | undefined): Record<string, Json> {
  return typeof value === 'object' && value !== null && !Array.isArray(value) ? value : {}
}

/** The project's own sources, by normalized filename, as the declarations stage describes exports with them. */
function ownSources(api: Api): ReadonlySet<string> {
  return new Set(api.analysis.project.sources.map(({source}) => nativeName(source.fileName)))
}

/** A public getter is read-only when emit leaves out every setter. Keep static and visibility modifiers. */
export function withoutInternalSetter(api: Api, member: Member): void {
  const parent = api.declaration(member.parent)
  const ts = api.analysis.compiler
  const nodes = member.symbol?.declarations ?? []
  if (!parent || !nodes.some(ts.isGetAccessorDeclaration)) return
  if (!allInternal(api, parent.exported.checker, nodes.filter(ts.isSetAccessorDeclaration))) return
  const {entity} = member
  const contract = objectOf(entity.data?.contract)
  const signature = entity.data?.signature
  if (contract.readonly === true || typeof signature !== 'string') return
  entity.data = {
    ...entity.data,
    signature: signature.replace(/^((?:(?:static|protected|abstract) )*)/u, '$1readonly '),
    contract: {...contract, readonly: true},
  }
}

/** Replace compiler facts, but keep native extension keys. Never restore a brand the compiler removed. */
export function reboundData(
  original: Record<string, Json> | undefined,
  replacement: Record<string, Json> | undefined,
): Record<string, Json> {
  const data = {...original, ...replacement}
  const {nominalBrand: _brand, staticNominalBrand: _static, ...extra} = objectOf(objectOf(original?.contract).native)
  if (!Object.keys(extra).length) return data
  const contract = objectOf(data.contract)
  return {...data, contract: {...contract, native: {...extra, ...objectOf(contract.native)}}}
}
