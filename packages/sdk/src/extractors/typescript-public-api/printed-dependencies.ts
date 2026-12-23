// What an export exported only as a type keeps of the values it otherwise leaves out of its text: those its kept types
// name (`type K = typeof k`, a computed member name `[key]`), whose types they're made of. A change to such a value's
// type changes the types that name it, so its declaration stays, as declaration emit prints it, and the change shows.
import type * as TypeScript from 'typescript'
import {baseOf, dottedPath, exportedLocals, importsOf, referenceOf} from './printed-references.ts'
import {boundBySignature, declaring, enclosingNamespace, merged} from './printed-scopes.ts'
import {resolvedName} from './printed-names.ts'
import {valueSide} from './printed-syntax.ts'

type Node = TypeScript.Node

/** Whether a module specifier used at a node names a module declaring the export, whose statements are its text. */
export type OwnModule = (specifier: string, at: Node) => boolean

/**
 * The value declarations a type-only export's text keeps: each one its kept declarations reach through a `typeof`
 * query, `typeof import("…")` or a computed member name, then each one those values reach in turn. A name is followed
 * as the compiler binds it in a declaration file: by scope among the export's emitted `statements` (the namespaces
 * around it and every declaration merged with them, past a signature's parameters), through an alias
 * (`import A = Inner`) and through an import of a module declaring the export (`ownModule`), to the value it names. A
 * variable is its declarator, a function its declaration and a class's static its member, found in the class that
 * declares it or one it extends; a class or namespace named as a whole is kept whole, a class with the class it
 * extends.
 */
export function typeDependencies(ts: typeof TypeScript, statements: readonly Node[], ownModule: OwnModule): ReadonlySet<Node> {
  return new Dependencies(ts, statements, ownModule).found()
}

class Dependencies {
  readonly #ts: typeof TypeScript
  /** The export's emitted statements: its top-level scope. */
  readonly #statements: readonly Node[]
  readonly #ownModule: OwnModule
  readonly #needed = new Set<Node>()
  /** Needed declarations whose own names are yet to be followed. */
  readonly #pending: Node[] = []

  constructor(ts: typeof TypeScript, statements: readonly Node[], ownModule: OwnModule) {
    this.#ts = ts
    this.#statements = statements
    this.#ownModule = ownModule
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

  /** Every value a node reaches (`typeof k`, `[key]`), and, outside the type side, a class's base, followed from it. */
  #visit(node: Node, typeSide: boolean): void {
    const ts = this.#ts
    if (typeSide && leftOut(ts, node)) return
    const reference = referenceOf(ts, node, typeSide)
    if (reference?.module === undefined && reference) this.#resolve(reference.path, node, new Set())
    else if (reference?.module !== undefined && this.#ownModule(reference.module, node)) this.#fromModule(reference.path, new Set())
    ts.forEachChild(node, child => this.#visit(child, typeSide))
  }

  /**
   * A dotted name used at `at`, found in the nearest scope declaring its first part, or else in the file's import of a
   * module declaring the export; none for a signature's parameter. `followed` are the aliases and classes followed to
   * get here, which aren't followed again.
   */
  #resolve(path: readonly string[], at: Node, followed: ReadonlySet<Node>): void {
    const ts = this.#ts
    const [first] = path
    if (first === undefined || boundBySignature(ts, at, first)) return
    for (let scope = enclosingNamespace(ts, at); ; scope = enclosingNamespace(ts, scope)) {
      const found = (scope ? merged(ts, scope) : this.#statements).flatMap(item => declaring(ts, item, first))
      if (found.length) {
        for (const declaration of found) this.#select(declaration, path.slice(1), followed)
        return
      }
      if (!scope) break
    }
    for (const imported of importsOf(ts, at.getSourceFile(), first)) {
      if (this.#ownModule(imported.module, at)) this.#fromModule([...imported.path, ...path.slice(1)], followed)
    }
  }

  /**
   * A dotted name in a module declaring the export, among the export's statements, its first part an export's name
   * bound to the local declarations it exports; the whole module for none.
   */
  #fromModule(path: readonly string[], followed: ReadonlySet<Node>): void {
    const [first] = path
    if (first === undefined) {
      for (const statement of this.#statements) this.#need(statement)
      return
    }
    const files = new Set(this.#statements.map(statement => statement.getSourceFile()))
    const locals = [...files].flatMap(file => exportedLocals(this.#ts, file, first))
    const found = this.#statements.flatMap(item => locals.flatMap(local => declaring(this.#ts, item, local)))
    for (const declaration of found) this.#select(declaration, path.slice(1), followed)
  }

  /** The rest of a dotted name in a declaration it starts at: an alias's target, a namespace's value or a class's static. */
  #select(declaration: Node, rest: readonly string[], followed: ReadonlySet<Node>): void {
    const ts = this.#ts
    const [next] = rest
    if (ts.isImportEqualsDeclaration(declaration)) this.#alias(declaration, rest, followed)
    else if (next === undefined) this.#need(declaration)
    else if (ts.isModuleDeclaration(declaration)) {
      for (const found of merged(ts, declaration).flatMap(item => declaring(ts, item, next))) this.#select(found, rest.slice(1), followed)
    } else if (ts.isClassDeclaration(declaration)) this.#static(declaration, rest, followed)
    else this.#need(declaration)
  }

  /** An alias's target (`import A = Inner`, `import M = require("./impl.js")`), with the rest of the name in it. */
  #alias(declaration: TypeScript.ImportEqualsDeclaration, rest: readonly string[], followed: ReadonlySet<Node>): void {
    const ts = this.#ts
    if (followed.has(declaration)) return
    const seen = new Set([...followed, declaration])
    const reference = declaration.moduleReference
    if (!ts.isExternalModuleReference(reference)) {
      const target = dottedPath(ts, reference)
      if (target) this.#resolve([...target, ...rest], declaration, seen)
    } else if (ts.isStringLiteral(reference.expression) && this.#ownModule(reference.expression.text, declaration)) {
      this.#fromModule(rest, seen)
    }
  }

  /** A class's static named by the rest of a name: its own, or else one it inherits from the class it extends. */
  #static(declaration: TypeScript.ClassDeclaration, rest: readonly string[], followed: ReadonlySet<Node>): void {
    const ts = this.#ts
    const [next] = rest
    const own = declaration.members.filter(member => isStatic(ts, member) && resolvedName(ts, member.name) === next)
    for (const member of own) this.#need(member)
    const base = baseOf(ts, declaration)
    if (!own.length && base && !followed.has(declaration)) {
      this.#resolve([...base, ...rest], declaration, new Set([...followed, declaration]))
    }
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
