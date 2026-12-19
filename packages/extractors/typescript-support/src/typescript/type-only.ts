import ts from 'typescript'

/** Statements directly inside a module symbol's source files or ambient module blocks. */
function moduleStatements(module: ts.Symbol): readonly ts.Statement[] {
  const statements: ts.Statement[] = []
  for (const declaration of module.declarations ?? []) {
    if (ts.isSourceFile(declaration)) {
      statements.push(...declaration.statements)
    } else if (ts.isModuleDeclaration(declaration) && declaration.body && ts.isModuleBlock(declaration.body)) {
      statements.push(...declaration.body.statements)
    }
  }
  return statements
}

/** Whether a local import declaration reaches its target only through a type-only import or re-export. */
function isTypeOnlyImport(checker: ts.TypeChecker, declaration: ts.Declaration, visited: Map<ts.Symbol, Set<string>>): boolean {
  if (ts.isImportSpecifier(declaration)) {
    if (ts.isTypeOnlyImportDeclaration(declaration)) return true
    const importDeclaration = declaration.parent.parent.parent
    const targetModule = checker.getSymbolAtLocation(importDeclaration.moduleSpecifier)
    if (!targetModule) return false
    const exportedName = (declaration.propertyName ?? declaration.name).text
    return isTypeOnlyExportWalk(checker, targetModule, exportedName, visited)
  }
  if (ts.isImportClause(declaration)) {
    if (ts.isTypeOnlyImportDeclaration(declaration)) return true
    const targetModule = checker.getSymbolAtLocation(declaration.parent.moduleSpecifier)
    return targetModule ? isTypeOnlyExportWalk(checker, targetModule, 'default', visited) : false
  }
  return ts.isNamespaceImport(declaration) && ts.isTypeOnlyImportDeclaration(declaration)
}

/** Whether one direct export declaration of `name` exposes it only as a type. */
function isTypeOnlyDirectDeclaration(checker: ts.TypeChecker, declaration: ts.Declaration, visited: Map<ts.Symbol, Set<string>>): boolean {
  if (ts.isExportSpecifier(declaration)) {
    if (ts.isTypeOnlyExportDeclaration(declaration)) return true
    const exportDeclaration = declaration.parent.parent
    if (exportDeclaration.moduleSpecifier) {
      const targetModule = checker.getSymbolAtLocation(exportDeclaration.moduleSpecifier)
      if (!targetModule) return false
      const exportedName = (declaration.propertyName ?? declaration.name).text
      return isTypeOnlyExportWalk(checker, targetModule, exportedName, visited)
    }
    const local = checker.getExportSpecifierLocalTargetSymbol(declaration)
    const localDeclarations = local?.declarations ?? []
    return localDeclarations.length > 0 && localDeclarations.every(item => isTypeOnlyImport(checker, item, visited))
  }
  if (ts.isNamespaceExport(declaration)) {
    return ts.isTypeOnlyExportDeclaration(declaration)
  }
  if (ts.isExportAssignment(declaration) && ts.isIdentifier(declaration.expression)) {
    const local = checker.getSymbolAtLocation(declaration.expression)
    const localDeclarations = local?.declarations ?? []
    return localDeclarations.length > 0 && localDeclarations.every(item => isTypeOnlyImport(checker, item, visited))
  }
  return false
}

function isTypeOnlyExportWalk(checker: ts.TypeChecker, module: ts.Symbol, name: string, visited: Map<ts.Symbol, Set<string>>): boolean {
  const seen = visited.get(module) ?? new Set<string>()
  if (seen.has(name)) return false
  seen.add(name)
  visited.set(module, seen)
  const direct = module.exports?.get(ts.escapeLeadingUnderscores(name))
  if (direct) {
    const declarations = direct.declarations ?? []
    return declarations.length > 0 && declarations.every(item => isTypeOnlyDirectDeclaration(checker, item, visited))
  }
  let matched = false
  for (const statement of moduleStatements(module)) {
    if (!ts.isExportDeclaration(statement) || statement.exportClause || !statement.moduleSpecifier) continue
    const targetModule = checker.getSymbolAtLocation(statement.moduleSpecifier)
    if (!targetModule) continue
    if (!checker.getExportsOfModule(targetModule).some(exported => exported.name === name)) continue
    matched = true
    if (!statement.isTypeOnly && !isTypeOnlyExportWalk(checker, targetModule, name, visited)) return false
  }
  return matched
}

/**
 * Whether `module` exports `name` only as a type (through `export type`, `export { type ... }`, `export type *`,
 * `import type`, or a chain of re-exports through one), omitting its runtime value binding.
 */
export function isTypeOnlyExport(checker: ts.TypeChecker, module: ts.Symbol, name: string): boolean {
  return isTypeOnlyExportWalk(checker, module, name, new Map())
}
