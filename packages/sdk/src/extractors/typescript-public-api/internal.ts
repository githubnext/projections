// What a package that sets `stripInternal` never publishes: the compiler leaves the declarations it emits that are
// marked `@internal` out of their declaration files, so they aren't the package's API. These utilities ask the
// project's own compiler which ones those are, where its declaration emit looks for the marker: a statement of a module
// or namespace, a class declaration's or an interface's member, or a constructor's parameter property. A type literal's,
// an object literal's and a class expression's members aren't emitted from their source, so they are never left out.
import type * as TypeScript from 'typescript'
import type {Api} from './api.ts'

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
  const ts = api.analysis.compiler
  const declarations = symbol?.declarations ?? []
  if (!declarations.length || !stripsInternal(api, checker)) return false
  const overloaded = declarations.some(declaration => overloadable(ts, declaration) && declaration.body === undefined)
  const emitted = declarations.filter(declaration => !(overloaded && overloadable(ts, declaration) && declaration.body !== undefined))
  return emitted.every(declaration => internalDeclaration(ts, declaration))
}

/** A declaration whose overloads are emitted without its implementation. */
function overloadable(
  ts: typeof TypeScript,
  declaration: TypeScript.Declaration,
): declaration is TypeScript.FunctionDeclaration | TypeScript.MethodDeclaration | TypeScript.ConstructorDeclaration {
  return ts.isFunctionDeclaration(declaration) || ts.isMethodDeclaration(declaration) || ts.isConstructorDeclaration(declaration)
}

/**
 * The node declaration emit reads `declaration`'s `@internal` marker from, if it reads one: a variable's statement, a
 * statement of a module or namespace, a class's or an interface's member, or a parameter property.
 */
function emittedNode(ts: typeof TypeScript, declaration: TypeScript.Declaration): TypeScript.Node | undefined {
  if (ts.isVariableDeclaration(declaration)) {
    const statement = declaration.parent.parent
    return ts.isVariableStatement(statement) && statementOfModule(ts, statement) ? statement : undefined
  }
  if (ts.isParameter(declaration)) {
    return ts.isParameterPropertyDeclaration(declaration, declaration.parent) ? declaration : undefined
  }
  const parent = declaration.parent
  if (ts.isClassDeclaration(parent) || ts.isInterfaceDeclaration(parent) || statementOfModule(ts, declaration)) return declaration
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
