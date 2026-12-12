// Plain data declared in TypeScript source, read without running it: a renderer's build options (`rendererConfig({…})`
// in its vite.config.ts) and the declared nouns they name, followed through `const`s and named imports. Only literals
// are read (strings, numbers, Booleans, arrays and objects, with spreads, `as const` and `satisfies`); anything else,
// such as a call or a function, is an error naming the file and line, so nothing is guessed.
import path from 'node:path'

/** Each object read's keys, by the object: the file and line that declares each. */
const keyLocations = new WeakMap()

/** Where an object a reader returned declares `key`: `{file, line}`, or undefined. */
export function keyLocation(object, key) {
  return keyLocations.get(object)?.[key]
}

/** The TypeScript files a relative import may name, as TypeScript resolves a `.js` specifier. */
function sourceCandidates(specifier) {
  const extension = path.posix.extname(specifier)
  const stem = extension ? specifier.slice(0, -extension.length) : specifier
  return [`${stem}.ts`, `${stem}.tsx`, `${stem}.mts`, specifier]
}

/**
 * Reads TypeScript modules of one revision through `read(file)` (repository-relative, `/`-separated), parsed with `ts`,
 * the TypeScript compiler's API.
 */
export function sourceReader(read, ts) {
  const files = new Map()
  const parse = file => {
    if (!files.has(file)) {
      const text = read(file)
      files.set(file, text === undefined ? undefined : ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true))
    }
    return files.get(file)
  }
  const lineOf = (file, node) => parse(file).getLineAndCharacterOfPosition(node.getStart()).line + 1
  const fail = (file, node, message) => {
    throw new Error(`${file}${node ? `:${lineOf(file, node)}` : ''}: ${message}`)
  }

  /** The value a top-level `const` or a named import of `file` binds `name` to, as its node and file. */
  function binding(file, name, at) {
    for (const statement of parse(file).statements) {
      if (ts.isVariableStatement(statement)) {
        const declaration = statement.declarationList.declarations.find(item => ts.isIdentifier(item.name) && item.name.text === name)
        if (declaration?.initializer) return {file, node: declaration.initializer}
      }
      const clause = ts.isImportDeclaration(statement) ? statement.importClause : undefined
      const bindings = clause?.namedBindings
      if (!clause || clause.isTypeOnly || !bindings || !ts.isNamedImports(bindings)) continue
      const element = bindings.elements.find(item => item.name.text === name && !item.isTypeOnly)
      if (!element) continue
      const specifier = statement.moduleSpecifier.text
      if (!specifier.startsWith('.')) fail(file, statement, `${name} is imported from a package, ${specifier}, which isn't read`)
      const target = sourceCandidates(path.posix.join(path.posix.dirname(file), specifier)).find(candidate => parse(candidate))
      if (!target) fail(file, statement, `${specifier} isn't a module of this revision`)
      return binding(target, element.propertyName?.text ?? name, statement)
    }
    return fail(file, at, `${name} isn't a top-level const or a named import`)
  }

  function propertyName(file, name) {
    if (ts.isIdentifier(name) || ts.isStringLiteral(name) || ts.isNoSubstitutionTemplateLiteral(name) || ts.isNumericLiteral(name)) {
      return name.text
    }
    return fail(file, name, 'a computed property name is not plain data')
  }

  /** An object literal's value, with where each of its keys is declared (see `keyLocation`). */
  function object(file, node) {
    const result = {}
    const locations = {}
    for (const item of node.properties) {
      if (ts.isSpreadAssignment(item)) {
        const spread = value(file, item.expression)
        Object.assign(result, spread)
        Object.assign(locations, keyLocations.get(spread))
      } else if (ts.isPropertyAssignment(item)) {
        const key = propertyName(file, item.name)
        result[key] = value(file, item.initializer)
        locations[key] = {file, line: lineOf(file, item)}
      } else if (ts.isShorthandPropertyAssignment(item)) {
        const found = binding(file, item.name.text, item)
        result[item.name.text] = value(found.file, found.node)
        locations[item.name.text] = {file, line: lineOf(file, item)}
      } else {
        fail(file, item, 'a method or accessor is not plain data')
      }
    }
    keyLocations.set(result, locations)
    return result
  }

  /** The plain value of an expression in `file`. */
  function value(file, node) {
    if (ts.isParenthesizedExpression(node) || ts.isAsExpression(node) || ts.isSatisfiesExpression(node)) {
      return value(file, node.expression)
    }
    if (ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node)) return node.text
    if (ts.isNumericLiteral(node)) return Number(node.text)
    if (node.kind === ts.SyntaxKind.TrueKeyword) return true
    if (node.kind === ts.SyntaxKind.FalseKeyword) return false
    if (ts.isIdentifier(node)) {
      const found = binding(file, node.text, node)
      return value(found.file, found.node)
    }
    if (ts.isArrayLiteralExpression(node)) {
      return node.elements.flatMap(element => (ts.isSpreadElement(element) ? value(file, element.expression) : [value(file, element)]))
    }
    if (ts.isObjectLiteralExpression(node)) return object(file, node)
    return fail(file, node, `${ts.SyntaxKind[node.kind]} is not plain data`)
  }

  /**
   * The object literal a renderer's vite.config.ts passes to `rendererConfig`, its properties unread: undefined when
   * the file is absent, and an error unless it calls `rendererConfig` once, with an object literal.
   */
  const rendererConfig = file => {
    const source = parse(file)
    if (!source) return undefined
    const calls = []
    const visit = node => {
      if (ts.isCallExpression(node) && ts.isIdentifier(node.expression) && node.expression.text === 'rendererConfig') calls.push(node)
      ts.forEachChild(node, visit)
    }
    visit(source)
    if (calls.length !== 1) fail(file, undefined, `calls rendererConfig ${calls.length} times, not once`)
    const [options] = calls[0].arguments
    if (!options || !ts.isObjectLiteralExpression(options)) fail(file, calls[0], 'rendererConfig takes no object literal')
    return options
  }

  /**
   * The property `name` of an object literal in `file`, read as plain data as JavaScript assigns it: the last property
   * or spread that sets it wins. Undefined when nothing sets it.
   */
  const property = (file, literal, name) => {
    for (const item of literal.properties.toReversed()) {
      if (ts.isPropertyAssignment(item) && propertyName(file, item.name) === name) return value(file, item.initializer)
      if (ts.isShorthandPropertyAssignment(item) && item.name.text === name) {
        const found = binding(file, name, item)
        return value(found.file, found.node)
      }
      if (ts.isSpreadAssignment(item)) {
        const spread = value(file, item.expression)
        if (spread !== null && typeof spread === 'object' && Object.hasOwn(spread, name)) return spread[name]
      }
    }
    return undefined
  }

  return {rendererConfig, property}
}
