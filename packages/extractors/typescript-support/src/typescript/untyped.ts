// Modules that resolved to JavaScript without declarations, which TypeScript types as an implicit `any` without
// `noImplicitAny`: a name imported from one is `any`, not a type that didn't resolve.
import ts from 'typescript'

/** Whether a module specifier resolved to JavaScript without declarations, which the compiler doesn't read. */
export type UntypedModule = (specifier: ts.StringLiteralLike) => boolean

const SCRIPTS = new Set(['.js', '.jsx', '.mjs', '.cjs'])

/**
 * Whether a module specifier in `program` resolved to JavaScript without declarations, when `program` types such a
 * module as an implicit `any`: without `noImplicitAny`, which `strict` turns on. The compiler keeps how it resolved
 * each specifier: on the program from TypeScript 5.3, on the source file before.
 */
export function untypedModules(program: ts.Program): UntypedModule | undefined {
  const options = program.getCompilerOptions()
  if (options.noImplicitAny ?? options.strict ?? false) return undefined
  return specifier => {
    const source = specifier.getSourceFile()
    const mode = ts.getModeForUsageLocation(source, specifier, options)
    const found = resolving(program)
      ? program.getResolvedModule(source, specifier.text, mode)
      : cached(source)
        ? source.resolvedModules.get(specifier.text, mode)
        : undefined
    const extension = found?.resolvedModule?.extension
    return extension !== undefined && SCRIPTS.has(extension)
  }
}

/** A specifier's resolution as the compiler keeps it. */
interface Resolution {
  resolvedModule?: {extension?: string}
}

/** TypeScript 5.3 and later keep resolutions on the program. */
function resolving(program: ts.Program): program is ts.Program & {
  getResolvedModule: (source: ts.SourceFile, name: string, mode: ts.ResolutionMode) => Resolution | undefined
} {
  return typeof Reflect.get(program, 'getResolvedModule') === 'function'
}

/** Earlier versions keep them on each source file. */
function cached(source: ts.SourceFile): source is ts.SourceFile & {
  resolvedModules: {get: (name: string, mode: ts.ResolutionMode) => Resolution | undefined}
} {
  const cache: unknown = Reflect.get(source, 'resolvedModules')
  return typeof cache === 'object' && cache !== null && typeof Reflect.get(cache, 'get') === 'function'
}

/** The module specifier an alias imports from: `import`, `import x = require()`, or a JavaScript `require()`. */
function importedFrom(declaration: ts.Node): ts.StringLiteralLike | undefined {
  for (let node = declaration; !ts.isSourceFile(node); node = node.parent) {
    if (ts.isImportDeclaration(node) || ts.isExportDeclaration(node)) {
      const specifier: ts.Expression | undefined = node.moduleSpecifier
      return specifier !== undefined && ts.isStringLiteralLike(specifier) ? specifier : undefined
    }
    if (ts.isImportEqualsDeclaration(node)) {
      const reference = node.moduleReference
      return ts.isExternalModuleReference(reference) && ts.isStringLiteralLike(reference.expression) ? reference.expression : undefined
    }
    if (ts.isVariableDeclaration(node)) {
      const initializer = node.initializer
      return initializer &&
        ts.isCallExpression(initializer) &&
        ts.isIdentifier(initializer.expression) &&
        initializer.expression.text === 'require' &&
        initializer.arguments[0] &&
        ts.isStringLiteralLike(initializer.arguments[0])
        ? initializer.arguments[0]
        : undefined
    }
    if (ts.isStatement(node)) return undefined
  }
  return undefined
}

/** The leftmost name of an entity name or property access (`ns` of `ns.Thing`). */
function leftmost(node: ts.Node): ts.Node {
  if (ts.isQualifiedName(node)) return leftmost(node.left)
  if (ts.isPropertyAccessExpression(node)) return leftmost(node.expression)
  return node
}

/** Whether an unresolved type node or name is imported from an untyped module, so it is an implicit `any`. */
export function implicitAny(checker: ts.TypeChecker, node: ts.Node, untyped: UntypedModule): boolean {
  if (ts.isImportTypeNode(node)) {
    return ts.isLiteralTypeNode(node.argument) && ts.isStringLiteral(node.argument.literal) && untyped(node.argument.literal)
  }
  const name = leftmost(
    ts.isTypeReferenceNode(node)
      ? node.typeName
      : ts.isExpressionWithTypeArguments(node)
        ? node.expression
        : ts.isTypeQueryNode(node)
          ? node.exprName
          : node,
  )
  const symbol = ts.isIdentifier(name) ? checker.getSymbolAtLocation(name) : undefined
  if (!symbol || !(symbol.flags & ts.SymbolFlags.Alias)) return false
  return (symbol.declarations ?? []).some(declaration => {
    const specifier = importedFrom(declaration)
    return specifier !== undefined && untyped(specifier)
  })
}
