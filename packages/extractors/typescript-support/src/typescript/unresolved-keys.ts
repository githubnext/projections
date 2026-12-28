// Syntax first: a class's or interface's members keyed by a value that didn't resolve (`[key](): void`, with `key`
// imported from a module that isn't installed). The checker has no name for such a member and folds it into an index
// signature no source declares (`[key: number]: () => void`), which code using the real key can't call, and which a
// comparison would call added. Each is drawn by its key as written instead (`[ key ]`, as a member keyed by the unique
// symbol it would be is named), and marked with the key.
import ts from 'typescript'
import {unresolvedType} from './errors.js'
import {computedName, declares} from './symbols.js'
import {entityText} from './syntax-nodes.js'

/** A member keyed by a value that didn't resolve, with its key's name as written. */
export interface UnresolvedKey {
  readonly member: ts.ClassElement | ts.TypeElement
  readonly name: ts.ComputedPropertyName
  /** The key's name as written, spaced as `memberName` writes a computed key (`[ key ]`). */
  readonly label: string
  /** What didn't resolve: the key's expression as written (`key`, `symbols.key`). */
  readonly key: string
  readonly static: boolean
  /** Whether it can only be read: `readonly`, or a getter no setter beside it pairs with. */
  readonly readonly: boolean
  /** The type its value is written with: a property's annotation, a getter's return, a setter's parameter's. */
  readonly written: ts.TypeNode | undefined
  /** A method's overloads after the first, which are one member with it, as the checker reads overloads. */
  readonly overloads: readonly (ts.ClassElement | ts.TypeElement)[]
  /** Whether it is `private`: not the API, but its key still keeps the checker from knowing the declaration's shape. */
  readonly hidden: boolean
}

/** The type a member's value is written with, if it writes one (a method's is its signature, read apart). */
function writtenType(member: ts.ClassElement | ts.TypeElement): ts.TypeNode | undefined {
  if (ts.isPropertySignature(member) || ts.isPropertyDeclaration(member) || ts.isGetAccessor(member)) return member.type
  else if (ts.isSetAccessor(member)) return member.parameters[0]?.type
  else return undefined
}

/** The members of a declaration's own body, a class's or an interface's. */
function ownMembers(declaration: ts.Declaration): readonly (ts.ClassElement | ts.TypeElement)[] {
  if (ts.isInterfaceDeclaration(declaration) || ts.isClassLike(declaration)) return declaration.members
  else return []
}

/** The members `symbol`'s declarations key by a value whose type didn't resolve. */
export function unresolvedKeys(checker: ts.TypeChecker, symbol: ts.Symbol): readonly UnresolvedKey[] {
  const keyed = (symbol.declarations ?? []).flatMap(ownMembers).flatMap(member => {
    const {name} = member
    if (name === undefined || !ts.isComputedPropertyName(name)) return []
    if (!unresolvedType(checker.getTypeAtLocation(name.expression))) return []
    return [{member, name, label: computedName(name), static: declares(member, ts.SyntaxKind.StaticKeyword)}]
  })
  // A getter and a setter for one key are one member, as the checker reads them: by the getter, which a setter makes
  // writable.
  const side = (item: (typeof keyed)[number]): string => `${item.static ? 'static' : 'instance'} ${item.label}`
  const getters = new Set(keyed.filter(item => ts.isGetAccessor(item.member)).map(side))
  const setters = new Set(keyed.filter(item => ts.isSetAccessor(item.member)).map(side))
  // A method's overloads for one key are one member too, drawn by the first.
  const method = (item: (typeof keyed)[number]): boolean => ts.isMethodSignature(item.member) || ts.isMethodDeclaration(item.member)
  const overloads = new Map<string, (ts.ClassElement | ts.TypeElement)[]>()
  for (const item of keyed.filter(method)) overloads.set(side(item), [...(overloads.get(side(item)) ?? []), item.member])
  return keyed
    .filter(item => !ts.isSetAccessor(item.member) || !getters.has(side(item)))
    .filter(item => !method(item) || overloads.get(side(item))?.[0] === item.member)
    .map(item => ({
      ...item,
      key: entityText(item.name.expression),
      readonly: declares(item.member, ts.SyntaxKind.ReadonlyKeyword) || (ts.isGetAccessor(item.member) && !setters.has(side(item))),
      written: writtenType(item.member),
      overloads: method(item) ? (overloads.get(side(item)) ?? []).slice(1) : [],
      // A private member isn't the API, whatever its key.
      hidden: declares(item.member, ts.SyntaxKind.PrivateKeyword),
    }))
}

/**
 * A keyed member's call signatures: a method's, with its overloads, as the checker gives an overloaded method's (one
 * with a body beside overloads isn't one), or none for a property or accessor.
 */
export function keyedSignatures(checker: ts.TypeChecker, item: UnresolvedKey): ts.Signature[] {
  const signatureOf = (element: ts.ClassElement | ts.TypeElement): ts.Signature | undefined =>
    ts.isMethodSignature(element) || ts.isMethodDeclaration(element) ? checker.getSignatureFromDeclaration(element) : undefined
  const implementation = (element: ts.ClassElement | ts.TypeElement): boolean =>
    ts.isMethodDeclaration(element) && element.body !== undefined && item.overloads.length > 0
  return [item.member, ...item.overloads].filter(element => !implementation(element)).flatMap(element => signatureOf(element) ?? [])
}
