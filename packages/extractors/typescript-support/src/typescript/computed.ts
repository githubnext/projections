// Syntax first: what a type the checker computes was computed from that didn't resolve. A conditional, mapped or
// indexed type evaluated over a name that didn't resolve gives an ordinary-looking result (`X extends string ? 1 : 2`
// gives `1 | 2` for an `X` that isn't there), so the names its syntax writes, and those of every type alias it names
// in turn, are what the declaration using it met.
import ts from 'typescript'
import {unresolvedNodes} from './unresolved-nodes.js'
import {entityText, importTypeText, targetOf} from './syntax-nodes.js'

/** A name that didn't resolve and where it's written. */
export interface Unread {
  node: ts.Node
  name: string
}

/** A node that didn't resolve, by the name it writes (`Hono`, `typeof key`, `import("x").Y`). */
function unread(node: ts.TypeNode | ts.Identifier): Unread {
  if (ts.isIdentifier(node)) return {node, name: node.text}
  else if (ts.isTypeReferenceNode(node)) return {node, name: entityText(node.typeName)}
  else if (ts.isExpressionWithTypeArguments(node)) return {node, name: entityText(node.expression)}
  else if (ts.isImportTypeNode(node)) return {node, name: importTypeText(node, '')}
  else if (ts.isTypeQueryNode(node)) return {node, name: `typeof ${entityText(node.exprName)}`}
  else return {node, name: node.getText(node.getSourceFile())}
}

/** The name a type reference or a heritage clause's expression writes (`Base` in `Base<T>`), or nothing for any other node. */
function referenceName(node: ts.Node): ts.EntityName | ts.Expression | undefined {
  if (ts.isTypeReferenceNode(node)) return node.typeName
  else if (ts.isExpressionWithTypeArguments(node)) return node.expression
  else return undefined
}

/** What the types a checker computes were computed from that didn't resolve, each type alias looked at once. */
export class Computed {
  readonly #checker: ts.TypeChecker
  readonly #aliases = new Map<ts.Symbol, readonly Unread[]>()

  constructor(checker: ts.TypeChecker) {
    this.#checker = checker
  }

  /** The names that didn't resolve in `node`'s syntax, and in every type alias it names, at any depth. */
  within(node: ts.Node): Unread[] {
    const found = unresolvedNodes(this.#checker, node).map(unread)
    const visit = (child: ts.Node): void => {
      const name = referenceName(child)
      const symbol = name && targetOf(this.#checker, name)
      if (symbol) found.push(...this.alias(symbol))
      ts.forEachChild(child, visit)
    }
    visit(node)
    return found
  }

  /** Hand `meet` each name that didn't resolve in `node`'s syntax and the type aliases it names (see `within`). */
  meetWithin(node: ts.Node, meet: (node: ts.Node, name: string) => void): void {
    for (const item of this.within(node)) meet(item.node, item.name)
  }

  /** Hand `meet` each name that didn't resolve that a type alias's right side was computed from (see `alias`). */
  meetAlias(symbol: ts.Symbol | undefined, meet: (node: ts.Node, name: string) => void): void {
    for (const item of this.alias(symbol)) meet(item.node, item.name)
  }

  /** What a type alias's right side was computed from that didn't resolve; nothing for any other symbol. */
  alias(symbol: ts.Symbol | undefined): readonly Unread[] {
    if (symbol === undefined || !(symbol.flags & ts.SymbolFlags.TypeAlias)) return []
    const known = this.#aliases.get(symbol)
    if (known) return known
    // An alias that names itself adds nothing while it's being looked at.
    this.#aliases.set(symbol, [])
    const found = (symbol.declarations ?? []).filter(ts.isTypeAliasDeclaration).flatMap(declaration => this.within(declaration.type))
    this.#aliases.set(symbol, found)
    return found
  }
}
