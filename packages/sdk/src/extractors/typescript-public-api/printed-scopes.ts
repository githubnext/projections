// How the `printed` stage finds a name a type-only export's types use, as the compiler binds it in a declaration file:
// by scope, in the export's emitted statements, through the namespaces around it and every declaration merged with them,
// past a signature's parameters, to the declarations a name binds, aliases (`import A = Inner`) among them.
import type * as TypeScript from 'typescript'
import {namespaceStatements} from './printed-companions.ts'
import {nameOf} from './printed-names.ts'

type Node = TypeScript.Node

/**
 * Whether a name at `at` is a parameter of a signature around it (`f(x: string): typeof x`), not a namespace's value.
 * A signature's own computed name (`[key](key: string)`) is outside its parameters' scope.
 */
export function boundBySignature(ts: typeof TypeScript, at: Node, name: string): boolean {
  let child = at
  for (let cursor = at.parent as Node | undefined; cursor && !ts.isModuleDeclaration(cursor) && !ts.isSourceFile(cursor);) {
    if (ts.isFunctionLike(cursor) && child !== cursor.name && cursor.parameters.some(parameter => binds(ts, parameter.name, name))) {
      return true
    }
    child = cursor
    cursor = cursor.parent
  }
  return false
}

function binds(ts: typeof TypeScript, binding: TypeScript.BindingName, name: string): boolean {
  if (ts.isIdentifier(binding)) return binding.text === name
  return binding.elements.some(element => !ts.isOmittedExpression(element) && binds(ts, element.name, name))
}

/** The namespace a node is declared in, or none at a file's top level. */
export function enclosingNamespace(ts: typeof TypeScript, node: Node): TypeScript.ModuleDeclaration | undefined {
  for (let cursor = node.parent as Node | undefined; cursor && !ts.isSourceFile(cursor); cursor = cursor.parent) {
    if (ts.isModuleDeclaration(cursor)) return cursor
  }
  return undefined
}

/** A namespace's statements and those of every namespace merged with it, in its enclosing namespace's merged ones too. */
export function merged(ts: typeof TypeScript, namespace: TypeScript.ModuleDeclaration): readonly TypeScript.Statement[] {
  return mergedDeclarations(ts, namespace).flatMap(item => namespaceStatements(ts, item))
}

/** The declarations of a namespace merged with it: those of its name in each declaration of the namespace around it. */
function mergedDeclarations(ts: typeof TypeScript, namespace: TypeScript.ModuleDeclaration): TypeScript.ModuleDeclaration[] {
  const outer = enclosingNamespace(ts, namespace)
  const parent = namespace.parent
  let siblings: readonly Node[] = [namespace]
  if (outer) siblings = merged(ts, outer)
  else if (ts.isSourceFile(parent)) siblings = parent.statements
  return siblings.filter(
    (item): item is TypeScript.ModuleDeclaration => ts.isModuleDeclaration(item) && item.name.text === namespace.name.text,
  )
}

/**
 * A statement's declarations named `name` that a value's name can bind to: a variable's declarators, a function, class,
 * enum or namespace, or an alias (`import A = Inner`).
 */
export function declaring(ts: typeof TypeScript, statement: Node, name: string): Node[] {
  if (ts.isVariableStatement(statement)) {
    return statement.declarationList.declarations.filter(item => ts.isIdentifier(item.name) && item.name.text === name)
  } else if (ts.isImportEqualsDeclaration(statement) && statement.name.text === name) {
    return [statement]
  } else if (isValueDeclaration(ts, statement) && nameOf(ts, statement) === name) {
    return [statement]
  } else {
    return []
  }
}

/** Whether a statement declares a value that isn't a variable: a function, class, enum or namespace. */
function isValueDeclaration(ts: typeof TypeScript, statement: Node): boolean {
  return (
    ts.isFunctionDeclaration(statement) ||
    ts.isClassDeclaration(statement) ||
    ts.isEnumDeclaration(statement) ||
    ts.isModuleDeclaration(statement)
  )
}
