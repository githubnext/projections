// The stage rules' TypeScript module graph (see stages-script.mjs): an SDK extractor library's files, and what its
// public entry exports, followed through `export … from`, `export *` and `import` then `export {…}` chains, parsed
// with the TypeScript compiler without resolving packages or building.
import {ts} from '../test-evidence.mjs'
import {npmSdk} from './names.mjs'
import {normalize, parent} from './paths.mjs'

export const sdkSources = 'packages/sdk/src'
const script = /\.[cm]?tsx?$/u
const test = /\.test\.[cm]?tsx?$/u
/** Directories that hold no library code: dependencies and tests. */
const skipped = new Set(['node_modules', 'test', 'tests', '__tests__'])

/**
 * The library's public entry: the source of the file the SDK's package.json `exports` entry for it names
 * (`./dist/extractors/<id>.js` is `src/extractors/<id>.ts`), else the SDK subpath's own file.
 */
export function scriptEntry(repo, library) {
  const subpath = `./${library.slice(npmSdk.length + 1)}`
  const exported = JSON.parse(repo.read('packages/sdk/package.json') ?? '{}').exports?.[subpath]
  const target = typeof exported === 'string' ? exported : (exported?.import ?? exported?.default)
  const built = typeof target === 'string' && /^\.\/dist\/(.+)\.[cm]?js$/u.exec(target)
  return built ? `packages/sdk/src/${built[1]}.ts` : `${sdkSources}/${subpath.slice(2)}.ts`
}

/** The library's files: its entry, and every module under its directory (`src/extractors/<id>/`), tests aside. */
export function scriptLibraryFiles(repo, library) {
  const entry = scriptEntry(repo, library)
  const walk = directory => [
    ...(repo.list(directory) ?? []).filter(name => script.test(name) && !test.test(name)).map(name => `${directory}/${name}`),
    ...(repo.directories?.(directory) ?? [])
      .filter(name => !skipped.has(name) && !name.startsWith('.'))
      .flatMap(name => walk(`${directory}/${name}`)),
  ]
  return [entry, ...walk(entry.replace(script, ''))].filter(file => repo.read(file) !== undefined)
}

/** The file a relative specifier names from `file`, as the SDK writes them (`./x.ts`, `./x.js`, `./x`), or undefined. */
function resolveFrom(repo, file, specifier) {
  if (!specifier.startsWith('.')) return undefined
  const path = normalize(`${parent(file)}/${specifier}`)
  const candidates = [path, path.replace(/\.[cm]?js$/u, '.ts'), `${path}.ts`, `${path}/index.ts`]
  return candidates.find(candidate => repo.read(candidate) !== undefined)
}

const hasExport = node => (ts.getModifiers?.(node) ?? []).some(modifier => modifier.kind === ts.SyntaxKind.ExportKeyword)

/** The names a statement declares: a function's, a class's or each variable's. */
export function declared(statement) {
  if ((ts.isFunctionDeclaration(statement) || ts.isClassDeclaration(statement)) && statement.name) return [statement.name.text]
  if (!ts.isVariableStatement(statement)) return []
  return statement.declarationList.declarations.filter(item => ts.isIdentifier(item.name)).map(item => item.name.text)
}

/**
 * What the module `file` exports, by name: each a declaration, `${file}#${name}`, where it's declared. `parse(file)`
 * gives a file's source, or undefined.
 */
export function scriptExports(repo, parse) {
  const memo = new Map()
  const exportsOf = file => {
    if (memo.has(file)) return memo.get(file)
    const out = new Map()
    memo.set(file, out)
    const source = parse(file)
    if (!source) return out
    const imports = new Map()
    for (const statement of source.statements) {
      if (!ts.isImportDeclaration(statement) || !ts.isStringLiteral(statement.moduleSpecifier)) continue
      const bindings = statement.importClause?.namedBindings
      if (!bindings || !ts.isNamedImports(bindings)) continue
      for (const element of bindings.elements) {
        imports.set(element.name.text, {from: statement.moduleSpecifier.text, name: (element.propertyName ?? element.name).text})
      }
    }
    const through = (specifier, name) => {
      const target = resolveFrom(repo, file, specifier)
      return target ? exportsOf(target).get(name) : undefined
    }
    const local = name => (imports.has(name) ? through(imports.get(name).from, imports.get(name).name) : `${file}#${name}`)
    for (const statement of source.statements) {
      if (hasExport(statement)) for (const name of declared(statement)) out.set(name, `${file}#${name}`)
      if (!ts.isExportDeclaration(statement) || statement.isTypeOnly) continue
      const specifier =
        statement.moduleSpecifier && ts.isStringLiteral(statement.moduleSpecifier) ? statement.moduleSpecifier.text : undefined
      const clause = statement.exportClause
      if (!clause && specifier) {
        const target = resolveFrom(repo, file, specifier)
        for (const [name, at] of target ? exportsOf(target) : []) if (name !== 'default' && !out.has(name)) out.set(name, at)
        continue
      }
      if (!clause || !ts.isNamedExports(clause)) continue
      for (const element of clause.elements) {
        const name = (element.propertyName ?? element.name).text
        const at = specifier ? through(specifier, name) : local(name)
        if (at) out.set(element.name.text, at)
      }
    }
    return out
  }
  return exportsOf
}
