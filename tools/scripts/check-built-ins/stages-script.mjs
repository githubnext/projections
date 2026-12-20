// The stage rules' TypeScript reader (see stages.mjs): an SDK extractor library's stage names and factories, and where
// it reads the definition's inputs, parsed with the TypeScript compiler without resolving imports or building.
import {inType, ts} from '../test-evidence.mjs'
import {npmSdk} from './names.mjs'
import {optionsModule} from './stages-text.mjs'

/** The SDK's extractor libraries, `@githubnext/projections-sdk/extractors/<id>`: the ones the stage rules read. */
const extractorLibrary = `${npmSdk}/extractors/`
const sdkSources = 'packages/sdk/src'
const script = /\.[cm]?tsx?$/u
const test = /\.test\.[cm]?tsx?$/u

/** The library's files: its export's module (`src/extractors/<id>.ts`) and the modules beside it in `src/extractors/<id>/`. */
export function scriptLibraryFiles(repo, library) {
  const module = `${sdkSources}/${library.slice(npmSdk.length + 1)}`
  const own = (repo.list(module) ?? []).filter(name => script.test(name) && !test.test(name)).map(name => `${module}/${name}`)
  return [`${module}.ts`, ...own].filter(file => repo.read(file) !== undefined)
}

const exported = node => (ts.getModifiers?.(node) ?? []).some(modifier => modifier.kind === ts.SyntaxKind.ExportKeyword)

const nodes = (root, visit) => {
  const walk = node => {
    visit(node)
    ts.forEachChild(node, walk)
  }
  walk(root)
}

/** The stage names an exported `stageNames(prefix, {KEY: 'name', …})` object declares, each `OBJECT.KEY`. */
function stageNames(statement) {
  if (!ts.isVariableStatement(statement) || !exported(statement)) return []
  return statement.declarationList.declarations.flatMap(declaration => {
    const call = declaration.initializer
    const object =
      call && ts.isCallExpression(call) && ts.isIdentifier(call.expression) && call.expression.text === 'stageNames' && call.arguments[1]
    if (!object || !ts.isObjectLiteralExpression(object) || !ts.isIdentifier(declaration.name)) return []
    return object.properties.filter(ts.isPropertyAssignment).map(property => `${declaration.name.text}.${property.name.getText()}`)
  })
}

/** Whether a return type names a stage: its type's name is or ends with `Stage` (`Stage<Analysis>`, `EffectStage`). */
const stageType = type => Boolean(type) && ts.isTypeReferenceNode(type) && /Stage$/u.test(type.typeName.getText())

/** An exported factory: `export function f(…): XStage`, or `export const f = (…): XStage =>`, as its body. */
function factories(statement) {
  if (ts.isFunctionDeclaration(statement) && exported(statement) && stageType(statement.type) && statement.body) return [statement.body]
  if (!ts.isVariableStatement(statement) || !exported(statement)) return []
  return statement.declarationList.declarations
    .map(declaration => declaration.initializer)
    .filter(value => value && (ts.isArrowFunction(value) || ts.isFunctionExpression(value)) && stageType(value.type))
    .map(value => value.body)
}

/** Whether a node reads the inputs: `x.inputs`, `x['inputs']`, the SDK's `inputs(context)` or a `{inputs}` binding. */
function readsInputs(node) {
  if (ts.isPropertyAccessExpression(node)) return node.name.text === 'inputs' && !inType(node)
  if (ts.isElementAccessExpression(node)) {
    return ts.isStringLiteralLike(node.argumentExpression) && node.argumentExpression.text === 'inputs'
  }
  if (ts.isCallExpression(node)) return ts.isIdentifier(node.expression) && node.expression.text === 'inputs'
  if (ts.isBindingElement(node) && ts.isObjectBindingPattern(node.parent)) return (node.propertyName ?? node.name).getText() === 'inputs'
  return false
}

/** The stage facts of a TypeScript library (see stages.mjs), or undefined for a library the rules don't read. */
export function scriptStages(repo, library) {
  if (!library.startsWith(extractorLibrary)) return undefined
  const names = []
  const built = new Set()
  const reads = []
  for (const file of scriptLibraryFiles(repo, library)) {
    const parsed = ts.createSourceFile(file, repo.read(file) ?? '', ts.ScriptTarget.ESNext, true)
    for (const statement of parsed.statements) {
      names.push(...stageNames(statement))
      for (const body of factories(statement)) {
        nodes(body, node => {
          if (ts.isPropertyAccessExpression(node)) built.add(node.getText().replaceAll(/\s/gu, ''))
        })
      }
    }
    const within = file.slice(sdkSources.length + 1)
    if (optionsModule(within, 'ts') || /(?:^|\/)main\.[cm]?ts$/u.test(within)) continue
    nodes(parsed, node => {
      if (!readsInputs(node)) return
      const {line} = parsed.getLineAndCharacterOfPosition(node.getStart(parsed))
      reads.push({file, line: line + 1, text: node.getText(parsed).split('\n')[0]})
    })
  }
  return {names, built, reads}
}
