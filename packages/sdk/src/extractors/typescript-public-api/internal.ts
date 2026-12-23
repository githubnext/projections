// What a package that sets `stripInternal` never publishes: the compiler leaves the declarations it emits that are
// marked `@internal` out of their declaration files, so they aren't the package's API. These utilities ask the
// project's own compiler which ones those are, where its declaration emit looks for the marker: a statement of a module
// or namespace, a class declaration's or an interface's member, or a constructor's parameter property. A type literal's,
// an object literal's and a class expression's members aren't emitted from their source, so they are never left out.
import type * as TypeScript from 'typescript'
import type {Api, Member} from './api.ts'
import {elementKey, elementsOf, memberKey} from './printed-syntax.ts'

/** A structured type's call and construct signatures, by the key of the member that draws them. */
const SIGNATURES = new Map<string, (type: TypeScript.Type) => readonly TypeScript.Signature[]>([
  ['call', type => type.getCallSignatures()],
  ['construct', type => type.getConstructSignatures()],
])

/** Whether the program `checker` belongs to compiles with `stripInternal`, so its `@internal` declarations aren't emitted. */
export function stripsInternal(api: Api, checker: TypeScript.TypeChecker): boolean {
  const program = api.analysis.project.programs.find(candidate => candidate.getTypeChecker() === checker)
  return program?.getCompilerOptions().stripInternal === true
}

/**
 * Whether the compiler's `stripInternal` leaves `declaration` out of the declaration file it emits: it, or a class,
 * interface or namespace declaring it, is marked `@internal` where declaration emit looks for the marker, in a source
 * file rather than a declaration file.
 */
export function internalDeclaration(ts: typeof TypeScript, declaration: TypeScript.Declaration): boolean {
  // A module's own declaration (`export * as api from …`) is its file, which nothing marks.
  if (ts.isSourceFile(declaration)) return false
  const source = declaration.getSourceFile()
  if (source.isDeclarationFile) return false
  // `isInternalDeclaration` is declaration emit's own test; every supported compiler exports it, though only 5.5 and
  // later declare it.
  for (let node = emittedNode(ts, declaration); node !== undefined; node = container(ts, node)) {
    if (ts.isInternalDeclaration(node, source)) return true
  }
  return false
}

/**
 * Whether a program with `stripInternal` (`stripsInternal`) leaves every declaration of `symbol` it would emit out of
 * its declaration files: a function's or method's implementation isn't emitted beside its overloads, so only they count.
 */
export function strippedInternal(api: Api, checker: TypeScript.TypeChecker, symbol: TypeScript.Symbol | undefined): boolean {
  return stripsInternal(api, checker) && allInternal(api.analysis.compiler, symbol?.declarations ?? [])
}

/**
 * Whether a program with `stripInternal` leaves a drawn member out of its declaration files: its property or method, or
 * for a constructor, call, construct or index signature, which has no symbol, every one of its container's declarations
 * of that kind (an index signature's of its key type).
 */
export function strippedMember(api: Api, member: Member): boolean {
  const parent = api.declaration(member.parent)
  if (!parent || !stripsInternal(api, parent.exported.checker)) return false
  const ts = api.analysis.compiler
  if (member.symbol) return allInternal(ts, member.symbol.declarations ?? [])
  const key = memberKey(member)
  const elements = (parent.exported.symbol.declarations ?? [])
    .flatMap(declaration => elementsOf(ts, declaration))
    .filter(
      (element): element is TypeScript.ClassElement | TypeScript.TypeElement =>
        elementKey(ts, element) === key && indexKeyed(ts, element, member.entity.label),
    )
  // A call or construct signature a supertype declares is emitted with it, so the group stays.
  const inherited = SIGNATURES.get(key)?.(parent.description.declared).some(
    signature => !elements.some(element => element === signature.declaration),
  )
  return !inherited && allInternal(ts, elements)
}

/** Whether `declarations` is some declarations, and every one emit would write is marked `@internal`. */
export function allInternal(ts: typeof TypeScript, declarations: readonly TypeScript.Declaration[]): boolean {
  if (!declarations.length) return false
  const overloaded = declarations.some(declaration => overloadable(ts, declaration) && declaration.body === undefined)
  const emitted = declarations.filter(declaration => !(overloaded && overloadable(ts, declaration) && declaration.body !== undefined))
  return emitted.every(declaration => internalDeclaration(ts, declaration))
}

/** Whether `element` is the index signature a member labelled `label` (`[string]`) draws, or isn't an index signature. */
function indexKeyed(ts: typeof TypeScript, element: TypeScript.Node, label: string | undefined): boolean {
  if (!ts.isIndexSignatureDeclaration(element)) return true
  return `[${element.parameters[0]?.type?.getText() ?? ''}]` === label
}

/** A declaration whose overloads are emitted without its implementation. */
function overloadable(
  ts: typeof TypeScript,
  declaration: TypeScript.Declaration,
): declaration is TypeScript.FunctionDeclaration | TypeScript.MethodDeclaration | TypeScript.ConstructorDeclaration {
  return ts.isFunctionDeclaration(declaration) || ts.isMethodDeclaration(declaration) || ts.isConstructorDeclaration(declaration)
}

/**
 * The node declaration emit reads `declaration`'s `@internal` marker from, if it reads one: a variable's statement (a
 * destructured one's too), a statement of a module or namespace, a class's, an interface's or an enum's member, or a
 * parameter property.
 */
function emittedNode(ts: typeof TypeScript, declaration: TypeScript.Declaration): TypeScript.Node | undefined {
  let named: TypeScript.Node = declaration
  while (ts.isBindingElement(named) || ts.isObjectBindingPattern(named) || ts.isArrayBindingPattern(named)) named = named.parent
  if (ts.isVariableDeclaration(named)) {
    const statement = named.parent.parent
    return ts.isVariableStatement(statement) && statementOfModule(ts, statement) ? statement : undefined
  }
  if (ts.isParameter(named)) {
    return ts.isParameterPropertyDeclaration(named, named.parent) ? named : undefined
  }
  const parent = named.parent
  const member = ts.isClassDeclaration(parent) || ts.isInterfaceDeclaration(parent) || ts.isEnumDeclaration(parent)
  if (member || statementOfModule(ts, named)) return named
  return undefined
}

/** The class, interface or namespace statement declaring `node`, whose own marker leaves out all it declares. */
function container(ts: typeof TypeScript, node: TypeScript.Node): TypeScript.Node | undefined {
  for (let cursor = node.parent; !ts.isSourceFile(cursor); cursor = cursor.parent) {
    if (ts.isClassDeclaration(cursor) || ts.isInterfaceDeclaration(cursor) || ts.isModuleDeclaration(cursor)) {
      return statementOfModule(ts, cursor) ? cursor : undefined
    }
  }
  return undefined
}

/** Whether `node` is a statement of a module (its file) or of a namespace's block. */
function statementOfModule(ts: typeof TypeScript, node: TypeScript.Node): boolean {
  return ts.isSourceFile(node.parent) || ts.isModuleBlock(node.parent)
}
