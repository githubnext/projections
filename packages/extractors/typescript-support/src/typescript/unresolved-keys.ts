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
}

/** The members of a declaration's own body, a class's or an interface's. */
function ownMembers(declaration: ts.Declaration): readonly (ts.ClassElement | ts.TypeElement)[] {
  if (ts.isInterfaceDeclaration(declaration) || ts.isClassLike(declaration)) return declaration.members
  else return []
}

/** The members `symbol`'s declarations key by a value whose type didn't resolve. */
export function unresolvedKeys(checker: ts.TypeChecker, symbol: ts.Symbol): readonly UnresolvedKey[] {
  return (symbol.declarations ?? []).flatMap(ownMembers).flatMap((member): UnresolvedKey[] => {
    const {name} = member
    if (name === undefined || !ts.isComputedPropertyName(name)) return []
    if (!unresolvedType(checker.getTypeAtLocation(name.expression))) return []
    return [
      {member, name, label: computedName(name), key: entityText(name.expression), static: declares(member, ts.SyntaxKind.StaticKeyword)},
    ]
  })
}
