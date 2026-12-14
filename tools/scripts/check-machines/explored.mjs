// Which machines a workspace's tests explore (../check-machines.mjs): a call to `explore` from
// @githubnext/projections-machine/testing, in code a test case runs, whose first argument is the machine's export,
// imported (perhaps renamed, through a namespace or a re-export) from the module that defines it. Its tests may import
// the source or the built module (`../dist/…js`), which maps back to its source through the workspace's tsconfig.json.
import {dirname, extname, join, relative, resolve, sep} from 'node:path'
import {importedPath, liveCode, nodesOf, scriptProgram, ts} from '../test-evidence.mjs'

export const testingModule = '@githubnext/projections-machine/testing'

/** The source extensions a module specifier's extension may stand for, in the order TypeScript tries them. */
const sources = {
  '.js': ['.ts', '.tsx', '.js'],
  '.jsx': ['.tsx', '.jsx'],
  '.mjs': ['.mts', '.mjs'],
  '.cjs': ['.cts', '.cjs'],
  '.ts': ['.ts'],
  '.tsx': ['.tsx'],
  '.mts': ['.mts'],
  '.cts': ['.cts'],
}
const extensionless = ['.ts', '.tsx', '.js', '.mjs', '/index.ts', '/index.tsx', '/index.js']

/** The workspace's compiled output directory and the source directory it compiles, from its tsconfig.json. */
function compiled(workspace, read) {
  const text = read(join(workspace, 'tsconfig.json'))
  const options = text === undefined ? undefined : ts.parseConfigFileTextToJson('tsconfig.json', text).config?.compilerOptions
  if (!options?.outDir) return undefined
  return {output: resolve(workspace, options.outDir), source: resolve(workspace, options.rootDir ?? '.')}
}

const inside = (directory, path) => path === directory || path.startsWith(`${directory}${sep}`)

/** The source file a relative module specifier in `from` names, its compiled output mapped back, or undefined. */
export function sourceFile(specifier, from, workspace, read) {
  if (!specifier.startsWith('.')) return undefined
  let path = resolve(dirname(from), specifier)
  const output = compiled(workspace, read)
  if (output && inside(output.output, path)) path = join(output.source, relative(output.output, path))
  const extension = extname(path)
  const stem = extension in sources ? path.slice(0, -extension.length) : path
  const candidates = extension in sources ? sources[extension].map(source => stem + source) : extensionless.map(suffix => path + suffix)
  return candidates.find(candidate => read(candidate) !== undefined)
}

/** Whether a top-level statement declares `name`. */
function declares(statement, name) {
  if (ts.isVariableStatement(statement)) {
    return statement.declarationList.declarations.some(declaration => ts.isIdentifier(declaration.name) && declaration.name.text === name)
  }
  return (ts.isFunctionDeclaration(statement) || ts.isClassDeclaration(statement)) && statement.name?.text === name
}

/** Where a module's export (or local) `name` is defined, `{file, name}`, following imports and re-exports. */
export function origin(file, name, workspace, read, seen = new Set()) {
  const key = `${file}#${name}`
  const text = read(file)
  if (text === undefined || seen.has(key)) return undefined
  seen.add(key)
  const follow = (specifier, imported) => {
    const target = sourceFile(specifier, file, workspace, read)
    return target && origin(target, imported, workspace, read, seen)
  }
  const statements = ts.createSourceFile(file, text, ts.ScriptTarget.ESNext, true).statements
  if (statements.some(statement => declares(statement, name))) return {file, name}
  // Explicit bindings first: a name a module imports or exports itself takes precedence over its `export *`s.
  const stars = []
  for (const statement of statements) {
    const specifier =
      statement.moduleSpecifier && ts.isStringLiteral(statement.moduleSpecifier) ? statement.moduleSpecifier.text : undefined
    if (ts.isImportDeclaration(statement) && specifier) {
      const named = statement.importClause?.namedBindings
      const element = named && ts.isNamedImports(named) && named.elements.find(item => item.name.text === name)
      if (element) return follow(specifier, (element.propertyName ?? element.name).text)
    } else if (ts.isExportDeclaration(statement) && !statement.isTypeOnly) {
      const clause = statement.exportClause
      if (!clause && specifier) stars.push(specifier)
      else if (clause && ts.isNamedExports(clause)) {
        const element = clause.elements.find(item => item.name.text === name)
        const local = element && (element.propertyName ?? element.name).text
        if (element && specifier) return follow(specifier, local)
        if (element && local !== name) return origin(file, local, workspace, read, seen)
      }
    }
  }
  for (const specifier of stars) {
    const found = follow(specifier, name)
    if (found) return found
  }
  return undefined
}

/**
 * The machines `tests` (absolute path to text) explore, as `file#name` keys of their definitions. `read` reads a file
 * of the repository by absolute path (undefined when there is none).
 */
export function exploredMachines(workspace, tests, read) {
  const candidates = new Map([...tests].filter(([, text]) => text.includes('explore')))
  if (!candidates.size) return new Set()
  const {checker, sourceFile: parsed} = scriptProgram(candidates)
  const explored = new Set()
  for (const path of candidates.keys()) {
    const source = parsed(path)
    const live = liveCode(checker, source)
    for (const call of nodesOf(source, node => ts.isCallExpression(node))) {
      const callee = importedPath(checker, call.expression)
      if (callee?.specifier !== testingModule || callee.path.join('.') !== 'explore' || !live.isLive(call)) continue
      const machine = call.arguments[0] && importedPath(checker, call.arguments[0])
      if (machine?.path.length !== 1) continue
      const target = sourceFile(machine.specifier, path, workspace, read)
      const found = target && origin(target, machine.path[0], workspace, read)
      if (found) explored.add(`${found.file}#${found.name}`)
    }
  }
  return explored
}
