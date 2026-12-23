// What an export exported only as a type keeps of the values it otherwise leaves out of its text: those its kept types
// name (`type K = typeof k`, a computed member name `[key]`), whose types they're made of. A change to such a value's
// type changes the types that name it, so its declaration stays, as declaration emit prints it, and the change shows.
import type * as TypeScript from 'typescript'
import {boundBySignature, declaring, enclosingNamespace, merged} from './printed-scopes.ts'
import {resolvedName, valueSide} from './printed-syntax.ts'

type Node = TypeScript.Node

/**
 * The value declarations a type-only export's text keeps: each one a `typeof` query or a computed member name in its
 * kept declarations names, found by scope among the export's emitted `statements`, then each one those values name in
 * turn. A variable is its declarator, a function its declaration and a class's static its member, found in the class
 * that declares it; a class or namespace named as a whole is kept whole, a class with the class it extends. A name a
 * signature's parameter binds is that parameter, no value of the export's.
 */
export function typeDependencies(ts: typeof TypeScript, statements: readonly Node[]): ReadonlySet<Node> {
  return new Dependencies(ts, statements).found()
}

class Dependencies {
  readonly #ts: typeof TypeScript
  /** The export's emitted statements: its top-level scope. */
  readonly #statements: readonly Node[]
  readonly #needed = new Set<Node>()
  /** Needed declarations whose own names are yet to be followed. */
  readonly #pending: Node[] = []

  constructor(ts: typeof TypeScript, statements: readonly Node[]) {
    this.#ts = ts
    this.#statements = statements
  }

  found(): ReadonlySet<Node> {
    for (const statement of this.#statements) this.#visit(statement, true)
    for (let node = this.#pending.pop(); node; node = this.#pending.pop()) this.#visit(node, false)
    return this.#needed
  }

  #need(node: Node): void {
    if (this.#needed.has(node)) return
    this.#needed.add(node)
    this.#pending.push(node)
  }

  /** Every name a node uses (`typeof k`, `[key]`), and, outside the type side, a class's base, resolved where it's used. */
  #visit(node: Node, typeSide: boolean): void {
    const ts = this.#ts
    if (typeSide && leftOut(ts, node)) return
    const path = referencePath(ts, node, typeSide)
    if (path) this.#resolve(path, node)
    ts.forEachChild(node, child => this.#visit(child, typeSide))
  }

  /** A dotted name used at `at`, found in the nearest scope declaring its first part; none for a signature's parameter. */
  #resolve(path: readonly string[], at: Node, classes: ReadonlySet<Node> = new Set()): void {
    const ts = this.#ts
    const [first] = path
    if (first === undefined || boundBySignature(ts, at, first)) return
    for (let scope = enclosingNamespace(ts, at); ; scope = enclosingNamespace(ts, scope)) {
      const found = (scope ? merged(ts, scope) : this.#statements).flatMap(item => declaring(ts, item, first))
      if (found.length) {
        for (const declaration of found) this.#select(declaration, path.slice(1), classes)
        return
      }
      if (!scope) return
    }
  }

  /** The rest of a dotted name in a declaration it starts at: a namespace's value, or a class's static, its own or inherited. */
  #select(declaration: Node, rest: readonly string[], classes: ReadonlySet<Node>): void {
    const ts = this.#ts
    const [next] = rest
    if (next === undefined) this.#need(declaration)
    else if (ts.isModuleDeclaration(declaration)) {
      for (const found of merged(ts, declaration).flatMap(item => declaring(ts, item, next))) this.#select(found, rest.slice(1), classes)
    } else if (ts.isClassDeclaration(declaration)) {
      const own = declaration.members.filter(member => isStatic(ts, member) && resolvedName(ts, member.name) === next)
      for (const member of own) this.#need(member)
      const base = baseOf(ts, declaration)
      // A static the class doesn't declare is one it inherits, found in the class it extends.
      if (!own.length && base && !classes.has(declaration)) {
        this.#resolve([...base, ...rest], declaration, new Set([...classes, declaration]))
      }
    } else this.#need(declaration)
  }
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

/**
 * The value a type names, as its dotted path: a `typeof` query's (`typeof Inner.k`) or a computed member name's
 * (`[key]`). Outside the type side, as in a class kept whole, the class a class extends too, whose statics it inherits.
 */
function referencePath(ts: typeof TypeScript, node: Node, typeSide: boolean): string[] | undefined {
  if (ts.isTypeQueryNode(node)) return dottedPath(ts, node.exprName)
  if (ts.isComputedPropertyName(node)) return dottedPath(ts, node.expression)
  if (!typeSide && ts.isClassDeclaration(node)) return baseOf(ts, node)
  return undefined
}

/** The dotted path of the class a class extends (`extends Inner.Base`), or none. */
function baseOf(ts: typeof TypeScript, declaration: TypeScript.ClassDeclaration): string[] | undefined {
  const extended = declaration.heritageClauses?.find(clause => clause.token === ts.SyntaxKind.ExtendsKeyword)?.types[0]
  return extended && dottedPath(ts, extended.expression)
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
