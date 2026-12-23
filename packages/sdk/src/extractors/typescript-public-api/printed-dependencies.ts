// What an export exported only as a type keeps of the values it otherwise leaves out of its text: those its kept types
// name (`type K = typeof k`, a computed member name `[key]`), whose types they're made of. A change to such a value's
// type changes the types that name it, so its declaration stays, as declaration emit prints it, and the change shows.
import type * as TypeScript from 'typescript'
import {namespaceStatements} from './printed-companions.ts'
import {nameOf, resolvedName, valueSide} from './printed-syntax.ts'

type Node = TypeScript.Node

/**
 * The value declarations a type-only export's text keeps: each one a `typeof` query or a computed member name in its
 * kept declarations names, found by scope among the export's emitted `statements`, then each one those values name in
 * turn. A variable is its declarator, a function its declaration and a class's static its member; a class or namespace
 * named as a whole is kept whole.
 */
export function typeDependencies(ts: typeof TypeScript, statements: readonly Node[]): ReadonlySet<Node> {
  const needed = new Set<Node>()
  const pending: Node[] = []
  const need = (node: Node) => {
    if (needed.has(node)) return
    needed.add(node)
    pending.push(node)
  }
  const select = (declaration: Node, rest: readonly string[]) => {
    const [next] = rest
    if (next === undefined) need(declaration)
    else if (ts.isModuleDeclaration(declaration)) {
      for (const found of merged(ts, declaration).flatMap(item => declaring(ts, item, next))) select(found, rest.slice(1))
    } else if (ts.isClassDeclaration(declaration)) {
      declaration.members.filter(member => isStatic(ts, member) && resolvedName(ts, member.name) === next).forEach(need)
    } else need(declaration)
  }
  const resolve = (path: readonly string[], at: Node) => {
    const [first] = path
    if (first === undefined) return
    for (let scope = enclosingNamespace(ts, at); ; scope = enclosingNamespace(ts, scope)) {
      const found = (scope ? merged(ts, scope) : statements).flatMap(item => declaring(ts, item, first))
      if (found.length) {
        for (const declaration of found) select(declaration, path.slice(1))
        return
      }
      if (!scope) return
    }
  }
  const visit = (node: Node, typeSide: boolean) => {
    if (typeSide && leftOut(ts, node)) return
    const path = referencePath(ts, node)
    if (path) resolve(path, node)
    ts.forEachChild(node, child => visit(child, typeSide))
  }
  for (const statement of statements) visit(statement, true)
  for (let node = pending.pop(); node; node = pending.pop()) visit(node, false)
  return needed
}

/** Whether a type-only export's text keeps a value declaration: one its types name, or a member of a class named whole. */
export function isNeeded(ts: typeof TypeScript, needed: ReadonlySet<Node>, node: Node): boolean {
  return needed.has(node) || (ts.isClassElement(node) && needed.has(node.parent))
}

/** Whether a type-only export's text leaves a declaration out: a variable, a function, or a class's constructor or static. */
function leftOut(ts: typeof TypeScript, node: Node): boolean {
  return ts.isVariableStatement(node) || ts.isFunctionDeclaration(node) || (ts.isClassElement(node) && valueSide(ts, node))
}

function isStatic(ts: typeof TypeScript, member: TypeScript.ClassElement): boolean {
  return valueSide(ts, member) && !ts.isConstructorDeclaration(member)
}

/** The value a type names, as its dotted path: a `typeof` query's (`typeof Inner.k`) or a computed member name's (`[key]`). */
function referencePath(ts: typeof TypeScript, node: Node): string[] | undefined {
  if (ts.isTypeQueryNode(node)) return dottedPath(ts, node.exprName)
  if (ts.isComputedPropertyName(node)) return dottedPath(ts, node.expression)
  return undefined
}

function dottedPath(ts: typeof TypeScript, node: Node): string[] | undefined {
  if (ts.isIdentifier(node)) return [node.text]
  if (ts.isQualifiedName(node)) return withName(dottedPath(ts, node.left), node.right)
  if (ts.isPropertyAccessExpression(node)) return withName(dottedPath(ts, node.expression), node.name)
  return undefined
}

function withName(path: string[] | undefined, name: TypeScript.MemberName): string[] | undefined {
  return path && [...path, name.text]
}

/** The namespace a node is declared in, or none at a file's top level. */
function enclosingNamespace(ts: typeof TypeScript, node: Node): TypeScript.ModuleDeclaration | undefined {
  for (let cursor = node.parent as Node | undefined; cursor && !ts.isSourceFile(cursor); cursor = cursor.parent) {
    if (ts.isModuleDeclaration(cursor)) return cursor
  }
  return undefined
}

/** A namespace's statements and those of the namespaces of its name merged with it beside it. */
function merged(ts: typeof TypeScript, namespace: TypeScript.ModuleDeclaration): readonly TypeScript.Statement[] {
  const parent = namespace.parent
  const siblings = ts.isModuleBlock(parent) || ts.isSourceFile(parent) ? parent.statements : [namespace]
  return siblings
    .filter(item => ts.isModuleDeclaration(item) && item.name.text === namespace.name.text)
    .flatMap(item => namespaceStatements(ts, item))
}

/** A statement's value declarations named `name`: a variable's declarators, or a function, class, enum or namespace. */
function declaring(ts: typeof TypeScript, statement: Node, name: string): Node[] {
  if (ts.isVariableStatement(statement)) {
    return statement.declarationList.declarations.filter(item => ts.isIdentifier(item.name) && item.name.text === name)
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
