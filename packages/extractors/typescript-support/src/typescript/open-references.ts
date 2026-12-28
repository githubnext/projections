// What a declaration's syntax refers to that another file can add to (see `openScope`), and the types it computes from
// them: with an ambient types package or module missing, what it reaches may lack what that would add.
import ts from 'typescript'
import {augmentable, DEPENDENCY_DIRECTORY, openScope} from './open-bases.js'
import {importedModule} from './printing.js'

/**
 * The names of what `nodes` refer to that another file can add to: an augmentable declaration (see `openScope`), or a
 * global function, which a declaration elsewhere can give another overload (`parseInt`). With `own`, as `openBases`.
 */
export function openReferences(checker: ts.TypeChecker, nodes: Iterable<ts.Node>, own = false): string[] {
  const found = new Set<string>()
  const visit = (node: ts.Node): void => {
    const named = ts.isIdentifier(node) ? checker.getSymbolAtLocation(node) : undefined
    const symbol = named && named.flags & ts.SymbolFlags.Alias ? checker.getAliasedSymbol(named) : named
    if (symbol && openReference(symbol, own)) found.add(openName(symbol))
    ts.forEachChild(node, visit)
  }
  for (const node of nodes) visit(node)
  return [...found].toSorted()
}

/**
 * The name `ambient` records for what a reference reaches: a declaration's own name, or a module, which the compiler
 * names by its file's path, as `import("web")`: by its package's path below `node_modules`, else by its file's name, so
 * no host path is written.
 */
export function openName(symbol: ts.Symbol): string {
  if (!(symbol.flags & ts.SymbolFlags.ValueModule) || !symbol.name.startsWith('"')) return symbol.name
  const file = symbol.name.slice(1, -1)
  const below = file.lastIndexOf(DEPENDENCY_DIRECTORY)
  const named = below < 0 ? importedModule(file) : file.slice(below + DEPENDENCY_DIRECTORY.length).replace(/\/index$/u, '')
  return `import(${JSON.stringify(named)})`
}

/** Whether a declaration is a module's or the global scope's own (or a module itself), not a parameter's or a function's local. */
function topLevel(declaration: ts.Node): boolean {
  const statement = ts.isVariableDeclaration(declaration) ? declaration.parent.parent : declaration
  if (ts.isSourceFile(statement)) return true
  else return ts.isSourceFile(statement.parent) || ts.isModuleBlock(statement.parent)
}

/**
 * Whether a declaration another file may add to is what a name refers to: an augmentable one in an open scope (with
 * `own`, the package's own interfaces, classes, enums and namespaces too), or a function in one (with `own`, the
 * package's own too), which an augmentation may give another overload.
 */
function openReference(symbol: ts.Symbol, own: boolean): boolean {
  const declarations = (symbol.declarations ?? []).filter(topLevel)
  const merging = (symbol.flags & (ts.SymbolFlags.Interface | ts.SymbolFlags.Class | ts.SymbolFlags.Enum | ts.SymbolFlags.Module)) !== 0
  if (augmentable(symbol) && declarations.some(declaration => openScope(declaration, own && merging))) return true
  else return (symbol.flags & ts.SymbolFlags.Function) !== 0 && declarations.some(declaration => openScope(declaration, own))
}

/**
 * Whether a declaration is one an augmentation adds (`declare module "web" { function extra(): void }` in another
 * module, or `declare global` in one): without the module that declares it, it's gone, though nothing that names it
 * is.
 */
export function augmentationOf(symbol: ts.Symbol): boolean {
  return (symbol.declarations ?? []).some(declaration => {
    const block = ts.findAncestor(declaration.parent, ts.isModuleDeclaration)
    if (block === undefined) return false
    const global = (block.flags & ts.NodeFlags.GlobalAugmentation) !== 0
    return global || (ts.isStringLiteral(block.name) && ts.isExternalModule(block.getSourceFile()))
  })
}
