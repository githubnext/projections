// What a declaration's type is read from among the package's own declarations: those its syntax names, through import
// aliases and the re-exports between them, at any depth, and, where its type is inferred, those its initializer or body
// names. A type the checker computes from them (`Wrap["x"] extends string ? 1 : 2`, `typeof v` for `const v = get(1)`)
// is only as sure as they are, and changes when they do, though the declaration itself doesn't.
import ts from 'typescript'
import {inferredType} from './ambient.js'

/** A dependency's files are under a `node_modules` directory, as the compiler names them. */
const DEPENDENCY_DIRECTORY = '/node_modules/'

/** Whether a file is the package's own, not a dependency's or the compiler's library. */
const own = (file: ts.SourceFile): boolean => !file.fileName.includes(DEPENDENCY_DIRECTORY)

/** Whether a file is one of the compiler's own libraries, as the compiler names them (`typescript/lib/lib.es5.d.ts`). */
const library = (file: ts.SourceFile): boolean => /\/typescript\/lib\/lib\.[^/]*\.d\.ts$/u.test(file.fileName)

/** Whether a file is a dependency's, not the package's own or the compiler's library (`lib.es5.d.ts`, which is read in full). */
const dependency = (file: ts.SourceFile): boolean => file.fileName.includes(DEPENDENCY_DIRECTORY) && !library(file)

/** What a statement's type is read from: the package's own statements, and its dependencies' (whose text isn't its own). */
interface Reads {
  readonly own: Set<ts.Node>
  readonly dependencies: Set<ts.Node>
}

/** The statement a declaration is written in, so its text is the whole of it: a variable's statement, else itself. */
export function statementOf(declaration: ts.Node): ts.Node {
  return ts.findAncestor(declaration, ts.isVariableStatement) ?? declaration
}

/** Whether a node is a function-like's body, which a declaration's type is read from only where it's inferred. */
function body(node: ts.Node): boolean {
  const parent = node.parent as ts.Node | undefined
  return parent !== undefined && ts.isFunctionLike(parent) && 'body' in parent && parent.body === node
}

/** Type nodes whose value the checker computes from what they name: an indexed access, `keyof`, a conditional, a mapped type, a query. */
export const computing = (node: ts.Node): boolean =>
  ts.isIndexedAccessTypeNode(node) ||
  (ts.isTypeOperatorNode(node) && node.operator === ts.SyntaxKind.KeyOfKeyword) ||
  ts.isConditionalTypeNode(node) ||
  ts.isMappedTypeNode(node) ||
  ts.isTypeQueryNode(node)

/** A statement as the closure walks it: where a computation reached it (`transparent`), every name in it is read. */
interface Step {
  readonly statement: ts.Node
  readonly transparent: boolean
}

/**
 * The declarations each declaration's type is read from, for one checker: the package's own, and, apart, its
 * dependencies' (a dependency's interface it indexes, whose member names a type that didn't resolve). What each
 * statement names is looked at once; each closure is walked from there.
 */
export class Closure {
  readonly #checker: ts.TypeChecker
  // What each statement names, read by name alone or, reached from a computation, through every name in it.
  readonly #named = new Map<ts.Node, readonly Step[]>()
  readonly #computed = new Map<ts.Node, readonly Step[]>()

  constructor(checker: ts.TypeChecker) {
    this.#checker = checker
  }

  /** `declarations` and the package's own declarations their types are read from, at any depth, in no order. */
  of(declarations: readonly ts.Node[]): Set<ts.Node> {
    return this.reads(declarations).own
  }

  /**
   * `declarations` and every declaration their types are read from, the package's own (and `declarations`, wherever
   * they are) and its dependencies' apart.
   */
  reads(declarations: readonly ts.Node[]): Reads {
    const found: Reads = {own: new Set(), dependencies: new Set()}
    const seen = {named: new Set<ts.Node>(), computed: new Set<ts.Node>()}
    const pending: Step[] = []
    for (const declaration of declarations) {
      const statement = statementOf(declaration)
      // What it's read from starts with the declaration itself, a dependency's included (`export {run} from "web"`).
      found.own.add(statement)
      pending.push({statement, transparent: false})
    }
    for (let step = pending.pop(); step !== undefined; step = pending.pop()) {
      const visited = step.transparent ? seen.computed : seen.named
      if (visited.has(step.statement)) continue
      visited.add(step.statement)
      if (own(step.statement.getSourceFile())) found.own.add(step.statement)
      else if (!found.own.has(step.statement)) found.dependencies.add(step.statement)
      pending.push(...this.#steps(step))
    }
    return found
  }

  /**
   * What one statement's type is read from directly. Reached from a type the checker computes (`transparent`:
   * `Box["user"]["id"]` reaching `Box`), every name in it is read, as the computation looks through it.
   */
  #steps({statement, transparent}: Step): readonly Step[] {
    const store = transparent ? this.#computed : this.#named
    const known = store.get(statement)
    if (known) return known
    const found: Step[] = []
    const inferred = (node: ts.Node): boolean =>
      ts.isVariableStatement(node) ? node.declarationList.declarations.some(inferredType) : inferredType(node)
    const reads = inferred(statement)
    const visit = (node: ts.Node): void => {
      if (body(node) && !reads && !inferred(node.parent)) return
      if (ts.isIdentifier(node) && (transparent || !opaque(this.#checker, node))) {
        const through = transparent || ts.findAncestor(node, computing) !== undefined
        for (const next of this.#declared(node)) found.push({statement: next, transparent: through})
      }
      ts.forEachChild(node, visit)
    }
    ts.forEachChild(statement, visit)
    store.set(statement, found)
    return found
  }

  /**
   * The statements an identifier names, the package's own and its dependencies', never the compiler's library: through
   * each import alias and re-export to its declaration; for a shorthand property (`{k}`), the value it's given.
   */
  #declared(identifier: ts.Identifier): ts.Node[] {
    const checker = this.#checker
    const shorthand = ts.isShorthandPropertyAssignment(identifier.parent) && identifier.parent.name === identifier
    let symbol = shorthand ? checker.getShorthandAssignmentValueSymbol(identifier.parent) : checker.getSymbolAtLocation(identifier)
    const found: ts.Node[] = []
    const seen = new Set<ts.Symbol>()
    while (symbol && !seen.has(symbol)) {
      seen.add(symbol)
      for (const declaration of symbol.declarations ?? []) {
        const file = declaration.getSourceFile()
        if ((own(file) || dependency(file)) && !ts.isSourceFile(declaration)) found.push(statementOf(alias(declaration)))
      }
      symbol = symbol.flags & ts.SymbolFlags.Alias ? checker.getImmediateAliasedSymbol(symbol) : undefined
    }
    return found
  }
}

/**
 * Whether a name is read by name alone: a class, interface or enum named as a type, outside a type the checker computes
 * from it, is that declaration, opaque, whatever it holds (its own entity says what), so what it names isn't read. A
 * type alias's argument (`Result<Request>`) isn't: the alias may compute from it.
 */
function opaque(checker: ts.TypeChecker, identifier: ts.Identifier): boolean {
  const named = checker.getSymbolAtLocation(identifier)
  const symbol = named && named.flags & ts.SymbolFlags.Alias ? checker.getAliasedSymbol(named) : named
  const declared = symbol !== undefined && (symbol.flags & (ts.SymbolFlags.Class | ts.SymbolFlags.Interface | ts.SymbolFlags.Enum)) !== 0
  return (
    declared &&
    ts.findAncestor(identifier.parent, ts.isTypeNode) !== undefined &&
    ts.findAncestor(identifier, computing) === undefined &&
    !aliasArgument(checker, identifier)
  )
}

/** Whether a node is inside a type argument given to a type alias (`Result<Request>`), which may compute from it. */
function aliasArgument(checker: ts.TypeChecker, node: ts.Node): boolean {
  const above = (child: ts.Node): ts.Node | undefined => child.parent
  for (let child = node, parent = above(node); parent !== undefined && !ts.isStatement(parent); child = parent, parent = above(parent)) {
    if (ts.isTypeReferenceNode(parent) && parent.typeArguments?.some(argument => argument === child)) {
      const named = checker.getSymbolAtLocation(parent.typeName)
      const symbol = named && named.flags & ts.SymbolFlags.Alias ? checker.getAliasedSymbol(named) : named
      if (symbol !== undefined && (symbol.flags & ts.SymbolFlags.TypeAlias) !== 0) return true
    }
  }
  return false
}

/** Whether any of `nodes` holds a type the checker computes (see `computing`). */
export function computedWithin(nodes: Iterable<ts.Node>): boolean {
  const found = (node: ts.Node): boolean => computing(node) || ts.forEachChild(node, found) === true
  for (const node of nodes) if (found(node)) return true
  return false
}

/** An import or re-export specifier's statement, which says what it asks for; any other declaration itself. */
function alias(declaration: ts.Node): ts.Node {
  return ts.findAncestor(declaration, node => ts.isImportDeclaration(node) || ts.isExportDeclaration(node)) ?? declaration
}

/** Whether a statement's type, or one it's read from, is inferred: any declaration's overloads may decide it. */
export function inferredWithin(statements: Iterable<ts.Node>): boolean {
  for (const statement of statements) {
    if (ts.isVariableStatement(statement) ? statement.declarationList.declarations.some(inferredType) : inferredType(statement)) return true
  }
  return false
}
