// Behavioural evidence in TypeScript and JavaScript tests, for the architecture checks (check-machines.mjs and
// check-built-ins.mjs): what a test file imports, and which of its code runs when its test cases run. A name in a
// comment or a string, a helper no test case reaches, a skipped test and a local declaration that shadows an import are
// not evidence. It parses and binds the files with TypeScript, without resolving their imports, so it needs no build.
import ts from 'typescript'

/** The modules whose `test`, `it`, `describe` and `suite` declare test cases, and the modifiers that skip one. */
const testModules = new Set(['node:test', 'vitest', '@playwright/test'])
const testFunctions = new Set(['test', 'it', 'describe', 'suite', 'default'])
const skipping = new Set(['skip', 'todo', 'fixme'])

/** A bound program of `files` (absolute path to text), its imports unresolved: `{checker, sourceFile(path)}`. */
export function scriptProgram(files) {
  // TypeScript names files with forward slashes on every platform.
  const slashed = path => path.replaceAll('\\', '/')
  const texts = new Map([...files].map(([path, text]) => [slashed(path), text]))
  const options = {allowJs: true, noResolve: true, noLib: true, types: [], target: ts.ScriptTarget.ESNext, jsx: ts.JsxEmit.Preserve}
  const host = {
    getSourceFile: (name, version) => (texts.has(name) ? ts.createSourceFile(name, texts.get(name), version, true) : undefined),
    getDefaultLibFileName: () => 'lib.d.ts',
    writeFile: () => undefined,
    getCurrentDirectory: () => '/',
    getCanonicalFileName: name => name,
    useCaseSensitiveFileNames: () => true,
    getNewLine: () => '\n',
    fileExists: name => texts.has(name),
    readFile: name => texts.get(name),
  }
  const program = ts.createProgram({rootNames: [...texts.keys()], options, host})
  return {checker: program.getTypeChecker(), sourceFile: path => program.getSourceFile(slashed(path))}
}

/** The import an identifier refers to, `{specifier, imported}` (`imported` is `*` for a namespace), or undefined. */
export function importOf(checker, identifier) {
  const declaration = checker.getSymbolAtLocation(identifier)?.declarations?.[0]
  if (!declaration) return undefined
  let imported
  if (ts.isImportSpecifier(declaration)) imported = (declaration.propertyName ?? declaration.name).text
  else if (ts.isNamespaceImport(declaration)) imported = '*'
  else if (ts.isImportClause(declaration)) imported = 'default'
  else return undefined
  let node = declaration
  while (node && !ts.isImportDeclaration(node)) node = node.parent
  return node && ts.isStringLiteral(node.moduleSpecifier) ? {specifier: node.moduleSpecifier.text, imported} : undefined
}

/**
 * What an expression names through an import: `{specifier, path}` for `name`, `name.member` or `namespace.name.member`,
 * `path` the imported name and the members after it, or undefined for anything else.
 */
export function importedPath(checker, expression) {
  const members = []
  let at = expression
  while (ts.isPropertyAccessExpression(at)) {
    members.unshift(at.name.text)
    at = at.expression
  }
  if (!ts.isIdentifier(at)) return undefined
  const binding = importOf(checker, at)
  if (!binding) return undefined
  if (binding.imported !== '*') return {specifier: binding.specifier, path: [binding.imported, ...members]}
  return members.length ? {specifier: binding.specifier, path: members} : undefined
}

/** Whether a call declares a test case (`true`), skips one (`'skipped'`) or neither (`false`). */
function testCall(checker, call) {
  const found = importedPath(checker, call.expression)
  if (!found || !testModules.has(found.specifier)) return false
  const [name, ...modifiers] = found.path
  if (!testFunctions.has(name)) return false
  return modifiers.some(modifier => skipping.has(modifier)) ? 'skipped' : true
}

const isFunction = node => ts.isFunctionLike(node) && 'body' in node && node.body !== undefined

/** The declaration in `sourceFile` an identifier refers to, when it is a function or a variable of the file's own. */
function localDeclaration(checker, sourceFile, identifier) {
  const declaration = checker.getSymbolAtLocation(identifier)?.valueDeclaration
  if (!declaration || declaration.getSourceFile() !== sourceFile) return undefined
  return ts.isFunctionDeclaration(declaration) || ts.isVariableDeclaration(declaration) ? declaration : undefined
}

/**
 * The code of `sourceFile` its test cases run: `isLive(node)`. A test case's callback is live, and so is everything
 * inside it and every function or variable of the file that live code refers to, transitively. Module scope is not:
 * code there runs on import, not as a test case. A skipped test case's callback never runs.
 */
export function liveCode(checker, sourceFile) {
  const live = new Set()
  const dead = new Set()
  const queue = []
  const mark = node => {
    if (live.has(node)) return
    live.add(node)
    queue.push(node)
  }
  const callbacks = call => call.arguments.filter(isFunction)
  function visitModule(node) {
    if (ts.isCallExpression(node)) {
      const kind = testCall(checker, node)
      if (kind === 'skipped') callbacks(node).forEach(callback => dead.add(callback))
      else if (kind) {
        callbacks(node).forEach(mark)
        node.arguments.filter(ts.isIdentifier).forEach(argument => {
          const declaration = localDeclaration(checker, sourceFile, argument)
          if (declaration) mark(declaration)
        })
      }
    }
    if (!isFunction(node)) ts.forEachChild(node, visitModule)
  }
  function visitLive(node) {
    if (ts.isCallExpression(node) && testCall(checker, node) === 'skipped') {
      callbacks(node).forEach(callback => dead.add(callback))
      return
    }
    const member = ts.isPropertyAccessExpression(node.parent) && node.parent.name === node
    if (ts.isIdentifier(node) && !member) {
      const declaration = localDeclaration(checker, sourceFile, node)
      if (declaration) mark(declaration)
    }
    ts.forEachChild(node, visitLive)
  }
  visitModule(sourceFile)
  while (queue.length) ts.forEachChild(queue.pop(), visitLive)
  return {
    any: live.size > 0,
    isLive(node) {
      for (let at = node; at; at = at.parent) {
        if (dead.has(at)) return false
        if (live.has(at)) return true
      }
      return false
    },
  }
}

/** Every node of `sourceFile` that `match` accepts, depth first. */
export function nodesOf(sourceFile, match) {
  const found = []
  const visit = node => {
    if (match(node)) found.push(node)
    ts.forEachChild(node, visit)
  }
  visit(sourceFile)
  return found
}

export {ts}
