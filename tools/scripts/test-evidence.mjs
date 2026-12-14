// Behavioural evidence in TypeScript and JavaScript tests, for the architecture checks (check-machines.mjs and
// check-built-ins.mjs): what a test file imports, and which of its code runs when its test cases run. A name in a
// comment or a string, a helper no test case reaches, code at module scope or directly in a suite, a skipped test and a
// local declaration that shadows an import are not evidence. It parses and binds the files with TypeScript, without resolving their imports, so it needs no build.
import ts from 'typescript'

/** The modules whose `test` and `it` declare test cases and `describe` and `suite` suites, and what skips either. */
const testModules = new Set(['node:test', 'vitest', '@playwright/test'])
const cases = new Set(['test', 'it', 'default'])
const suites = new Set(['describe', 'suite'])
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
  // A type-only import (`import type {x}`, `import {type x}`) is erased: nothing of it runs.
  let node = declaration
  for (; node && !ts.isImportDeclaration(node); node = node.parent) if (node.isTypeOnly) return undefined
  if (!node || !ts.isStringLiteral(node.moduleSpecifier)) return undefined
  return {specifier: node.moduleSpecifier.text, imported}
}

/** Whether a node is in a type (`typeof x` in an annotation or an alias), which TypeScript erases. */
export function inType(node) {
  for (let at = node.parent; at; at = at.parent) if (ts.isTypeNode(at) || ts.isTypeAliasDeclaration(at)) return true
  return false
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

/** Whether an argument is an options object that skips the test statically (`{skip: true}`, `{todo: 'why'}`). */
function skipsStatically(argument) {
  if (!ts.isObjectLiteralExpression(argument)) return false
  return argument.properties.some(property => {
    if (!ts.isPropertyAssignment(property) || !skipping.has(property.name.text)) return false
    const value = property.initializer
    return value.kind === ts.SyntaxKind.TrueKeyword || (ts.isStringLiteralLike(value) && value.text !== '')
  })
}

/** What a call declares: a test `case`, a `suite`, a `skipped` one, or undefined for any other call. */
function testCall(checker, call) {
  const found = importedPath(checker, call.expression)
  if (!found || !testModules.has(found.specifier)) return undefined
  const [name, ...modifiers] = found.path
  if (!cases.has(name) && !suites.has(name)) return undefined
  if (modifiers.some(modifier => skipping.has(modifier)) || call.arguments.some(skipsStatically)) return 'skipped'
  return [name, ...modifiers].some(part => suites.has(part)) ? 'suite' : 'case'
}

const isFunction = node => ts.isFunctionLike(node) && 'body' in node && node.body !== undefined

/**
 * The function of `sourceFile` an identifier refers to: a function declaration, or a variable initialized with a
 * function expression. A variable initialized otherwise isn't one: its initializer runs where it is declared.
 */
function localFunction(checker, sourceFile, identifier) {
  const declaration = checker.getSymbolAtLocation(identifier)?.valueDeclaration
  if (!declaration || declaration.getSourceFile() !== sourceFile) return undefined
  if (ts.isFunctionDeclaration(declaration)) return declaration
  const initializer = ts.isVariableDeclaration(declaration) ? declaration.initializer : undefined
  return initializer && isFunction(initializer) ? initializer : undefined
}

/**
 * The code of `sourceFile` its test cases run: `isLive(node)`, and `any`, whether it declares a test case. A test
 * case's callback is live, and so is everything inside it and every function of the file that live code refers to,
 * transitively. Module scope and a suite's own callback are not (they run as the file loads, to declare the cases),
 * nor is a variable's initializer there, nor a skipped test case.
 */
export function liveCode(checker, sourceFile) {
  const live = new Set()
  const dead = new Set()
  const declaring = new Set()
  const queue = []
  const mark = node => {
    if (live.has(node)) return
    live.add(node)
    queue.push(node)
  }
  const callbacks = call =>
    call.arguments.flatMap(argument => {
      if (isFunction(argument)) return [argument]
      const found = ts.isIdentifier(argument) && localFunction(checker, sourceFile, argument)
      return found ? [found] : []
    })
  // Module scope and suites: find the test cases they declare.
  function visitScope(node) {
    if (ts.isCallExpression(node)) {
      const kind = testCall(checker, node)
      if (kind === 'skipped') callbacks(node).forEach(callback => dead.add(callback))
      else if (kind === 'case') callbacks(node).forEach(mark)
      else if (kind === 'suite') {
        for (const callback of callbacks(node).filter(found => !declaring.has(found))) {
          declaring.add(callback)
          ts.forEachChild(callback, visitScope)
        }
      }
    }
    if (!isFunction(node)) ts.forEachChild(node, visitScope)
  }
  function visitLive(node) {
    if (ts.isTypeNode(node)) return
    if (ts.isCallExpression(node) && testCall(checker, node) === 'skipped') {
      callbacks(node).forEach(callback => dead.add(callback))
      return
    }
    const member = ts.isPropertyAccessExpression(node.parent) && node.parent.name === node
    if (ts.isIdentifier(node) && !member) {
      const found = localFunction(checker, sourceFile, node)
      if (found) mark(found)
    }
    ts.forEachChild(node, visitLive)
  }
  visitScope(sourceFile)
  while (queue.length) ts.forEachChild(queue.pop(), visitLive)
  return {
    any: live.size > 0,
    isLive(node) {
      if (inType(node)) return false
      // Live first: a callback a skipped test shares with a test that runs still runs.
      for (let at = node; at; at = at.parent) {
        if (live.has(at)) return true
        if (dead.has(at)) return false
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
