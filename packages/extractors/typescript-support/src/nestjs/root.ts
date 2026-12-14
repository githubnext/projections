import path from 'node:path'
import ts from 'typescript'
import {readSource, sourcePath, type ExtractorContext} from '../shared.js'
import {optionalString, slash, sourceFile, within} from './model.js'
import {MAX_BOOTSTRAP_FILES_NAMED} from '../constants.js'

export interface RootModule {
  file: string
  name: string
  entry?: string
}

/** The one source file that calls `NestFactory`, `src/main.ts` by convention. */
async function bootstrapFile(context: ExtractorContext): Promise<string> {
  const conventional = context.files.includes('src/main.ts') ? ['src/main.ts'] : []
  const candidates = conventional.length
    ? conventional
    : (
        await Promise.all(
          context.files
            .filter(
              file =>
                sourceFile.test(file) &&
                !file.endsWith('.d.ts') &&
                !/(?:^|\/)node_modules\//u.test(file) &&
                !/\.(?:spec|test|e2e-spec)\.[cm]?tsx?$/u.test(file),
            )
            .map(async file => ((await readSource(context, file)).includes('NestFactory.') ? file : undefined)),
        )
      ).filter((file): file is string => file !== undefined)
  if (candidates.length !== 1) {
    throw new Error(
      candidates.length
        ? `More than one bootstrap file calls NestFactory (${candidates.slice(0, MAX_BOOTSTRAP_FILES_NAMED).join(', ')}). Set inputs.entry to the application's main file, or inputs.module to "<file>#<module class>".`
        : 'No bootstrap file calling NestFactory was found (src/main.ts by convention). Set inputs.entry to the application\'s main file, or inputs.module to "<file>#<module class>".',
    )
  }
  return candidates[0]!
}

/** The first argument of the first `NestFactory.create*` call in `source`. */
function factoryArgument(source: ts.SourceFile): ts.Expression | undefined {
  let argument: ts.Expression | undefined
  const visit = (node: ts.Node): void => {
    if (argument) return
    if (
      ts.isCallExpression(node) &&
      ts.isPropertyAccessExpression(node.expression) &&
      ts.isIdentifier(node.expression.expression) &&
      node.expression.expression.text === 'NestFactory' &&
      ['create', 'createApplicationContext', 'createMicroservice'].includes(node.expression.name.text)
    ) {
      argument = node.arguments[0]
      return
    }
    ts.forEachChild(node, visit)
  }
  visit(source)
  return argument
}

/**
 * The repository source a bare `specifier` in `importer` names through the compiler options' `paths` or `baseUrl`
 * (`@app/app.module`, `src/app.module.js`), resolved as TypeScript resolves it: a `.js` specifier names its `.ts`
 * source. `undefined` for a package.
 */
function aliased(root: string, importer: string, specifier: string, options: ts.CompilerOptions): string | undefined {
  if (!options.paths && options.baseUrl === undefined) return undefined
  const resolved = ts.resolveModuleName(specifier, importer, options, ts.sys).resolvedModule?.resolvedFileName
  if (!resolved || resolved.endsWith('.d.ts') || !sourceFile.test(resolved)) return undefined
  const file = path.resolve(resolved)
  return within(root, file) && !file.split(path.sep).includes('node_modules') ? slash(path.relative(root, file)) : undefined
}

/**
 * The root module named by `inputs.module` (`file#Export`), or found from the bootstrap file; `options` gives the
 * compiler options for a directory, whose `paths` and `baseUrl` the bootstrap file's import may go through.
 */
export async function rootModule(context: ExtractorContext, options: (directory: string) => ts.CompilerOptions): Promise<RootModule> {
  const configured = optionalString(context, 'module')
  if (configured) {
    const separator = configured.lastIndexOf('#')
    if (separator <= 0 || separator === configured.length - 1) {
      throw new Error('inputs.module must be "<file>#<exported module class>", for example "src/app.module.ts#AppModule"')
    }
    return {file: await sourcePath(context, configured.slice(0, separator)), name: configured.slice(separator + 1)}
  }
  const entry = (optionalString(context, 'entry') ?? '') || (await bootstrapFile(context))
  const text = await readSource(context, entry)
  const source = ts.createSourceFile(entry, text, ts.ScriptTarget.Latest, true)
  const argument = factoryArgument(source)
  if (!argument || !ts.isIdentifier(argument)) {
    throw new Error(`${entry} does not pass a module class to NestFactory.create directly. Set inputs.module to "<file>#<module class>".`)
  }
  const local = argument.text
  for (const statement of source.statements) {
    if (!ts.isImportDeclaration(statement) || !ts.isStringLiteral(statement.moduleSpecifier)) continue
    const bindings = statement.importClause?.namedBindings
    if (!bindings || !ts.isNamedImports(bindings)) continue
    const element = bindings.elements.find(item => item.name.text === local)
    if (!element) continue
    const specifier = statement.moduleSpecifier.text
    let file: string | undefined
    if (specifier.startsWith('.')) {
      const base = path.posix.join(path.posix.dirname(entry), specifier.replace(/\.[cm]?js$/u, ''))
      file = [`${base}.ts`, `${base}.tsx`, `${base}/index.ts`, base].find(candidate => context.files.includes(candidate))
    } else {
      const root = await sourcePath(context, '.')
      const importer = await sourcePath(context, entry)
      file = aliased(root, importer, specifier, options(path.dirname(importer)))
      if (!file || !context.files.includes(file)) {
        throw new Error(
          `${entry} imports ${local} from ${specifier}, which is neither a relative path nor a tsconfig \`paths\` or \`baseUrl\` alias of a source file. Set inputs.module to "<file>#<module class>".`,
        )
      }
    }
    if (!file) throw new Error(`Cannot find the module ${specifier} that ${entry} imports ${local} from.`)
    return {file: await sourcePath(context, file), name: (element.propertyName ?? element.name).text, entry}
  }
  throw new Error(`${entry} passes ${local} to NestFactory, but does not import it by name. Set inputs.module to "<file>#<module class>".`)
}
