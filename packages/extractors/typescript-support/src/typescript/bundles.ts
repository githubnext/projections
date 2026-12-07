// A bundle of ambient module declarations (as dts-buddy writes) among a program's entry points, and the ambient
// sources it was built from, which it copies: kept beside it, they would declare everything a second time (TS6200).
import ts from 'typescript'

let printer: ts.Printer | undefined
/** A script's top-level statements as printed without comments, so formatting doesn't tell copies apart. */
function statements(file: string, text: string | undefined): string[] | undefined {
  if (text === undefined || !/\.d\.[cm]?ts$/u.test(file)) return undefined
  const source = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, false)
  // A module (one that imports or exports) declares nothing globally, and augments rather than bundles.
  if (ts.isExternalModule(source)) return undefined
  printer ??= ts.createPrinter({removeComments: true})
  const print = printer
  return source.statements.map(statement => print.printNode(ts.EmitHint.Unspecified, statement, source))
}

/**
 * The ambient sources among `roots` a bundle among the `entries` was built from: scripts each of whose top-level
 * statements (a `declare module` block, a global namespace) the bundle holds as they are, at least one of them a module
 * declaration. A source that holds anything else, such as a block that merges more into a module, is kept.
 */
export function superseded(roots: readonly string[], entries: ReadonlySet<string>, texts: ReadonlyMap<string, string>): Set<string> {
  const bundled = roots.filter(file => entries.has(file)).flatMap(file => statements(file, texts.get(file)) ?? [])
  if (!bundled.some(statement => statement.startsWith('declare module'))) return new Set()
  const copies = new Set(bundled)
  return new Set(
    roots.filter(file => {
      if (entries.has(file)) return false
      const own = statements(file, texts.get(file))
      return (
        own !== undefined && own.some(statement => statement.startsWith('declare module')) && own.every(statement => copies.has(statement))
      )
    }),
  )
}
