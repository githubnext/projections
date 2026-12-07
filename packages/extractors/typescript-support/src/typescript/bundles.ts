// A bundle of ambient module declarations (as dts-buddy writes) among a program's entry points, and the ambient
// sources it is built from, which would declare everything it declares a second time (TS6200).
import ts from 'typescript'

/** What a script, a source that isn't a module, declares at its top level: modules by name, and global names. */
interface Declared {
  modules: Set<string>
  globals: Set<string>
  /** Whether it holds a statement of another kind, which no bundle stands for. */
  other: boolean
}

/** What a source declares at its top level, unless it is a module (it imports or exports), which declares no globals. */
function declared(file: string, text: string | undefined): Declared | undefined {
  if (text === undefined || !/\.d\.[cm]?ts$/u.test(file)) return undefined
  const source = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, false)
  if (ts.isExternalModule(source)) return undefined
  const found: Declared = {modules: new Set(), globals: new Set(), other: false}
  for (const statement of source.statements) {
    if (ts.isModuleDeclaration(statement)) {
      ;(ts.isStringLiteral(statement.name) ? found.modules : found.globals).add(statement.name.text)
    } else if (
      (ts.isInterfaceDeclaration(statement) ||
        ts.isTypeAliasDeclaration(statement) ||
        ts.isFunctionDeclaration(statement) ||
        ts.isClassDeclaration(statement) ||
        ts.isEnumDeclaration(statement)) &&
      statement.name
    ) {
      found.globals.add(statement.name.text)
    } else if (ts.isVariableStatement(statement)) {
      for (const variable of statement.declarationList.declarations) {
        if (ts.isIdentifier(variable.name)) found.globals.add(variable.name.text)
        else found.other = true
      }
    } else {
      found.other = true
    }
  }
  return found
}

/**
 * The ambient sources among `roots` that a bundle among the `entries` supersedes: scripts that declare some of its
 * modules and nothing it doesn't declare too, as the sources it is built from do. Keeping them would declare its
 * modules twice; one that declares anything else is kept, so what the bundle uses from it still resolves.
 */
export function superseded(roots: readonly string[], entries: ReadonlySet<string>, texts: ReadonlyMap<string, string>): Set<string> {
  const bundles = roots
    .filter(file => entries.has(file))
    .flatMap(file => declared(file, texts.get(file)) ?? [])
    .filter(bundle => bundle.modules.size > 0)
  const modules = new Set(bundles.flatMap(bundle => [...bundle.modules]))
  const globals = new Set(bundles.flatMap(bundle => [...bundle.globals]))
  return new Set(
    roots.filter(file => {
      if (entries.has(file)) return false
      const source = declared(file, texts.get(file))
      return (
        source !== undefined &&
        !source.other &&
        source.modules.size > 0 &&
        [...source.modules].every(name => modules.has(name)) &&
        [...source.globals].every(name => globals.has(name))
      )
    }),
  )
}
