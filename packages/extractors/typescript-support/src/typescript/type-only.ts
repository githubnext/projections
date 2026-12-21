import ts from 'typescript'

interface WalkResult {
  readonly typeOnly: boolean
  readonly matched: boolean
  readonly cyclic: boolean
}

const RUNTIME: WalkResult = {typeOnly: false, matched: false, cyclic: false}
const TYPE_ONLY_MATCH: WalkResult = {typeOnly: true, matched: true, cyclic: false}
const ACTIVE_CYCLE: WalkResult = {typeOnly: true, matched: false, cyclic: true}

interface WalkState {
  /** `(module, name)` pairs currently on the active recursion stack. */
  readonly active: Map<ts.Symbol, Set<string>>
  /** Completed, cycle-independent results for `(module, name)` pairs (plus any proven runtime results). */
  readonly completed: Map<ts.Symbol, Map<string, boolean>>
}

/** Records a completed traversal result in `state.completed`. */
function recordCompleted(state: WalkState, module: ts.Symbol, name: string, value: boolean): void {
  const results = state.completed.get(module) ?? new Map<string, boolean>()
  results.set(name, value)
  state.completed.set(module, results)
}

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

/** Combines every declaration's walk result: runtime if any is runtime, otherwise tracks matched boundaries and cycles. */
function allTypeOnly(declarations: readonly ts.Declaration[], check: (declaration: ts.Declaration) => WalkResult): WalkResult {
  if (declarations.length === 0) return RUNTIME
  let matched = false
  let cyclic = false
  for (const declaration of declarations) {
    const result = check(declaration)
    if (!result.typeOnly) return RUNTIME
    if (result.matched) matched = true
    if (result.cyclic) cyclic = true
  }
  return {typeOnly: true, matched, cyclic}
}

/** Whether a local import declaration reaches its target only through a type-only import or re-export. */
function isTypeOnlyImport(checker: ts.TypeChecker, declaration: ts.Declaration, state: WalkState): WalkResult {
  if (ts.isImportSpecifier(declaration)) {
    if (ts.isTypeOnlyImportDeclaration(declaration)) return TYPE_ONLY_MATCH
    const importDeclaration = declaration.parent.parent.parent
    const targetModule = checker.getSymbolAtLocation(importDeclaration.moduleSpecifier)
    if (!targetModule) return RUNTIME
    const exportedName = (declaration.propertyName ?? declaration.name).text
    return isTypeOnlyExportWalk(checker, targetModule, exportedName, state)
  }
  if (ts.isImportClause(declaration)) {
    if (ts.isTypeOnlyImportDeclaration(declaration)) return TYPE_ONLY_MATCH
    const targetModule = checker.getSymbolAtLocation(declaration.parent.moduleSpecifier)
    if (!targetModule) return RUNTIME
    return isTypeOnlyExportWalk(checker, targetModule, 'default', state)
  }
  if (ts.isNamespaceImport(declaration) && ts.isTypeOnlyImportDeclaration(declaration)) return TYPE_ONLY_MATCH
  return RUNTIME
}

/** Whether one direct export declaration of `name` exposes it only as a type. */
function isTypeOnlyDirectDeclaration(checker: ts.TypeChecker, declaration: ts.Declaration, state: WalkState): WalkResult {
  if (ts.isExportSpecifier(declaration)) {
    if (ts.isTypeOnlyExportDeclaration(declaration)) return TYPE_ONLY_MATCH
    const exportDeclaration = declaration.parent.parent
    if (exportDeclaration.moduleSpecifier) {
      const targetModule = checker.getSymbolAtLocation(exportDeclaration.moduleSpecifier)
      if (!targetModule) return RUNTIME
      const exportedName = (declaration.propertyName ?? declaration.name).text
      return isTypeOnlyExportWalk(checker, targetModule, exportedName, state)
    }
    const local = checker.getExportSpecifierLocalTargetSymbol(declaration)
    return allTypeOnly(local?.declarations ?? [], item => isTypeOnlyImport(checker, item, state))
  }
  if (ts.isNamespaceExport(declaration)) {
    return ts.isTypeOnlyExportDeclaration(declaration) ? TYPE_ONLY_MATCH : RUNTIME
  }
  if (ts.isExportAssignment(declaration) && ts.isIdentifier(declaration.expression)) {
    const local = checker.getSymbolAtLocation(declaration.expression)
    return allTypeOnly(local?.declarations ?? [], item => isTypeOnlyImport(checker, item, state))
  }
  return RUNTIME
}

function isTypeOnlyExportWalk(checker: ts.TypeChecker, module: ts.Symbol, name: string, state: WalkState): WalkResult {
  const cached = state.completed.get(module)?.get(name)
  if (cached !== undefined) return cached ? TYPE_ONLY_MATCH : RUNTIME
  const activeNames = state.active.get(module)
  if (activeNames?.has(name)) return ACTIVE_CYCLE
  const nextActive = activeNames ?? new Set<string>()
  nextActive.add(name)
  state.active.set(module, nextActive)
  try {
    const direct = module.exports?.get(ts.escapeLeadingUnderscores(name))
    if (direct) {
      const result = allTypeOnly(direct.declarations ?? [], item => isTypeOnlyDirectDeclaration(checker, item, state))
      if (!result.typeOnly || !result.cyclic) {
        recordCompleted(state, module, name, result.typeOnly && result.matched)
      }
      return result
    }
    let hasStarMatch = false
    let matched = false
    let cyclic = false
    for (const statement of moduleStatements(module)) {
      if (!ts.isExportDeclaration(statement) || statement.exportClause || !statement.moduleSpecifier) continue
      const targetModule = checker.getSymbolAtLocation(statement.moduleSpecifier)
      if (!targetModule) continue
      if (!checker.getExportsOfModule(targetModule).some(exported => exported.name === name)) continue
      hasStarMatch = true
      if (statement.isTypeOnly) {
        matched = true
        continue
      }
      const result = isTypeOnlyExportWalk(checker, targetModule, name, state)
      if (!result.typeOnly) {
        recordCompleted(state, module, name, false)
        return RUNTIME
      }
      if (result.matched) matched = true
      if (result.cyclic) cyclic = true
    }
    if (!hasStarMatch) {
      recordCompleted(state, module, name, false)
      return RUNTIME
    }
    if (!cyclic) {
      recordCompleted(state, module, name, matched)
      return matched ? TYPE_ONLY_MATCH : RUNTIME
    }
    return {typeOnly: true, matched, cyclic: true}
  } finally {
    nextActive.delete(name)
    if (nextActive.size === 0) state.active.delete(module)
  }
}

/**
 * Whether `symbol` has a runtime value surface that `export type` changes (a class, function, variable, enum, or value
 * namespace). Pure interfaces, type aliases, and namespaces of types alone have the same surface either way.
 */
export function hasRuntimeSurface(symbol: ts.Symbol | undefined): boolean {
  if (!symbol || !(symbol.flags & ts.SymbolFlags.Value)) return false
  return Boolean(symbol.flags & ts.SymbolFlags.Class) || !(symbol.flags & (ts.SymbolFlags.Interface | ts.SymbolFlags.TypeAlias))
}

/**
 * Whether `module` exports `name` only as a type (through `export type`, `export { type ... }`, `export type *`,
 * `import type`, or a chain of re-exports through one), omitting its runtime value binding.
 */
export function isTypeOnlyExport(checker: ts.TypeChecker, module: ts.Symbol, name: string): boolean {
  const result = isTypeOnlyExportWalk(checker, module, name, {active: new Map(), completed: new Map()})
  return result.typeOnly && result.matched
}
