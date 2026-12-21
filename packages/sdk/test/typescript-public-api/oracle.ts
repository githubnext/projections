// The compiler oracle for typescript-public-api (docs/design/public-api-fidelity.md, move 3): a consumer generated from
// the compiler's view of a package, type-checked against two revisions with one program per entry point, and the
// verdict api-compatibility gives the same two revisions.
import {mkdirSync, readFileSync, writeFileSync} from 'node:fs'
import path from 'node:path'
import ts from 'typescript'
import {createRulesRuntime} from '@githubnext/projections-comparator-runtime'
import type {Extraction} from '@githubnext/projections-sdk/extractors/typescript-public-api'
import {PACKAGE} from './package.ts'

/** How many times a consumer is checked and its failing lines dropped before generation gives up. */
const PRUNE_ROUNDS = 12
const FORMAT = ts.TypeFormatFlags.NoTruncation

/** The module specifier a consumer imports an entry point by. */
export function specifier(subpath: string): string {
  return subpath === '.' ? PACKAGE : `${PACKAGE}/${subpath.replace(/^\.\//u, '')}`
}

/** Type-checks consumers against one revision of the package, written at `root`. */
export class Revision {
  readonly #options: ts.CompilerOptions
  readonly #consumers: string
  #count = 0

  constructor(root: string, entrypoints: Record<string, string>) {
    const paths = Object.fromEntries(Object.entries(entrypoints).map(([subpath, file]) => [specifier(subpath), [path.join(root, file)]]))
    this.#options = {
      strict: true,
      noEmit: true,
      target: ts.ScriptTarget.ES2022,
      module: ts.ModuleKind.ESNext,
      moduleResolution: ts.ModuleResolutionKind.Bundler,
      skipLibCheck: true,
      types: [],
      paths,
    }
    this.#consumers = path.join(root, '.consumers')
    mkdirSync(this.#consumers, {recursive: true})
  }

  /** A program over one consumer, written as `text`, with the consumer's source file. */
  program(text: string): {program: ts.Program; file: ts.SourceFile} {
    const file = path.join(this.#consumers, `consumer-${this.#count++}.ts`)
    writeFileSync(file, text)
    const program = ts.createProgram({rootNames: [file], options: this.#options, host: cachedHost(this.#options)})
    const source = program.getSourceFile(file)
    if (!source) throw new Error(`The consumer ${file} wasn't read`)
    return {program, file: source}
  }

  /** The errors in a consumer, each as `line: TScode message`, lines from 0. */
  errors(text: string): Diagnosed[] {
    const {program, file} = this.program(text)
    return ts.getPreEmitDiagnostics(program, file).map(diagnostic => ({
      line: diagnostic.start === undefined ? -1 : file.getLineAndCharacterOfPosition(diagnostic.start).line,
      code: diagnostic.code,
      message: ts.flattenDiagnosticMessageText(diagnostic.messageText, ' '),
    }))
  }
}

export interface Diagnosed {
  readonly line: number
  readonly code: number
  readonly message: string
}

/** Formats a consumer's errors as one line each, `TS2339 (line 4): Property 'close' does not exist…`. */
export function described(errors: readonly Diagnosed[]): string {
  return errors.map(error => `TS${error.code} (line ${error.line + 1}): ${error.message}`).join('\n')
}

const libraries = new Map<string, ts.SourceFile>()

/** A compiler host that parses TypeScript's own library files once for every program. */
function cachedHost(options: ts.CompilerOptions): ts.CompilerHost {
  const host = ts.createCompilerHost(options, true)
  const libraryDirectory = path.dirname(ts.getDefaultLibFilePath(options))
  const read = host.getSourceFile.bind(host)
  host.getSourceFile = (file, version, onError, create) => {
    if (path.dirname(file) !== libraryDirectory) return read(file, version, onError, create)
    const cached = libraries.get(file)
    if (cached) return cached
    const parsed = read(file, version, onError, create)
    if (parsed) libraries.set(file, parsed)
    return parsed
  }
  return host
}

/**
 * A consumer of `subpath`, from the compiler's view of `revision`, not from the extractor's model, whose blind spots it
 * would inherit: each export imported, called and constructed with arguments of the parameters' types, its properties
 * read and written, its interfaces implemented, its classes extended, and each result assigned to a variable of the type
 * this revision gives it. Lines that don't compile here are dropped, so what's left compiles: another revision where it
 * doesn't breaks a consumer.
 */
export function generateConsumer(revision: Revision, subpath: string): string {
  const module = specifier(subpath)
  const names = exportedNames(revision, module)
  // Each type as a consumer writes its name: its type parameters' defaults applied, an error where one is required.
  const seed = [
    ...names.map(name => `import {${name}} from '${module}'`),
    ...names.map((name, index) => `declare const seed${index}: ${name}`),
  ]
  const {program, file} = revision.program(seed.join('\n'))
  const checker = program.getTypeChecker()
  const declared = new Map<string, ts.Type>()
  for (const statement of file.statements) {
    const variable = ts.isVariableStatement(statement) ? statement.declarationList.declarations[0] : undefined
    const written = variable?.type && ts.isTypeReferenceNode(variable.type) ? variable.type.typeName.getText(file) : undefined
    const type = variable && checker.getTypeAtLocation(variable.name)
    if (written && type && !(type.flags & ts.TypeFlags.Any)) declared.set(written, type)
  }
  const writer = new Writer(checker)
  for (const statement of file.statements) {
    if (!ts.isImportDeclaration(statement) || !statement.importClause?.namedBindings) continue
    if (!ts.isNamedImports(statement.importClause.namedBindings)) continue
    for (const element of statement.importClause.namedBindings.elements) {
      const exported = checker.getSymbolAtLocation(element.name)
      if (exported) writer.export(module, element.name.text, exported, declared.get(element.name.text))
    }
  }
  return prune(revision, writer.lines)
}

/** The names `module` exports, but `default`, as the compiler lists them. */
function exportedNames(revision: Revision, module: string): string[] {
  const {program, file} = revision.program(`import * as api from '${module}'\n`)
  const checker = program.getTypeChecker()
  const statement = file.statements[0]
  const symbol = statement && ts.isImportDeclaration(statement) ? checker.getSymbolAtLocation(statement.moduleSpecifier) : undefined
  if (!symbol) throw new Error(`${module} doesn't resolve`)
  return checker
    .getExportsOfModule(symbol)
    .map(exported => exported.name)
    .filter(name => name !== 'default')
}

/** `lines` without those that fail to compile, repeatedly, as dropping a declaration fails the lines using it. */
function prune(revision: Revision, generated: readonly string[]): string {
  let lines = [...generated]
  for (let round = 0; round < PRUNE_ROUNDS; round++) {
    const failing = new Set(revision.errors(lines.join('\n')).map(error => error.line))
    if (!failing.size) return lines.join('\n')
    lines = lines.filter((_, index) => !failing.has(index))
  }
  throw new Error(`The generated consumer still fails after ${PRUNE_ROUNDS} rounds of pruning`)
}

/** Writes a consumer's statements, one per line. */
class Writer {
  readonly lines: string[] = []
  readonly #checker: ts.TypeChecker
  #count = 0

  constructor(checker: ts.TypeChecker) {
    this.#checker = checker
  }

  /** Every use of `exported`, imported as `name`; `declared` is its type as a consumer names it, when it has one. */
  export(module: string, name: string, exported: ts.Symbol, declared: ts.Type | undefined): void {
    this.lines.push(`import {${name}} from '${module}'`)
    const target = exported.flags & ts.SymbolFlags.Alias ? this.#checker.getAliasedSymbol(exported) : exported
    if (target.flags & ts.SymbolFlags.Value) this.#value(name, target)
    if (declared) this.#type(name, target, declared)
  }

  /** A value's uses: calling it, constructing it, and reading its properties (a namespace's members, a class's statics). */
  #value(name: string, symbol: ts.Symbol): void {
    const type = this.#typeOf(symbol)
    if (!type) return
    for (const signature of type.getCallSignatures()) this.#call(name, signature, '')
    for (const signature of type.getConstructSignatures()) this.#call(name, signature, 'new ')
    this.#members(name, type, ['prototype'])
  }

  /** A type's uses: a value of it called and its members read, written and called, implemented when it's an object, extended when a class. */
  #type(name: string, symbol: ts.Symbol, declared: ts.Type): void {
    const value = this.#declare(name)
    for (const signature of declared.getCallSignatures()) this.#call(value, signature, '')
    // A primitive's or a literal union's members are the language's, not the package's.
    if (declared.flags & ts.TypeFlags.Object) this.#members(value, declared, [])
    if (symbol.flags & ts.SymbolFlags.Class) this.lines.push(`class ${this.#name()} extends ${name} {}`)
    if (symbol.flags & ts.SymbolFlags.Interface) this.#implement(name, declared)
    if (symbol.flags & ts.SymbolFlags.TypeAlias) {
      const expanded = this.#checker.typeToString(declared, undefined, FORMAT | ts.TypeFormatFlags.InTypeAlias)
      // Both directions: a reader of the alias, and a producer of a value of it.
      this.lines.push(`const ${this.#name()}: ${expanded} = ${value}`)
      this.lines.push(`const ${this.#name()}: ${name} = ${this.#declare(expanded)}`)
    }
  }

  /** Each property of `type` on `target`: read into a variable of its type, written back, and called when it's a method. */
  #members(target: string, type: ts.Type, skipped: readonly string[]): void {
    for (const property of this.#checker.getPropertiesOfType(type)) {
      if (skipped.includes(property.name) || property.name.startsWith('__')) continue
      const access = `${target}[${JSON.stringify(property.name)}]`
      const propertyType = this.#typeOf(property)
      if (!propertyType) continue
      const read = this.#name()
      this.lines.push(`const ${read}: ${this.#text(propertyType)} = ${access}`)
      if (property.flags & ts.SymbolFlags.Property) this.lines.push(`${access} = ${read}`)
      for (const signature of propertyType.getCallSignatures()) this.#call(access, signature, '')
    }
  }

  /** An object literal of an interface's required members, each a declared value of the type it has here. */
  #implement(name: string, type: ts.Type): void {
    const members = this.#checker
      .getPropertiesOfType(type)
      .filter(property => !(property.flags & ts.SymbolFlags.Optional))
      .map(property => {
        const propertyType = this.#typeOf(property)
        return propertyType && `${JSON.stringify(property.name)}: ${this.#declare(this.#text(propertyType))}`
      })
    if (members.includes(undefined)) return
    this.lines.push(`const ${this.#name()}: ${name} = {${members.join(', ')}}`)
  }

  /** Calls `callee` with arguments of its parameters' types: the required ones alone, then every one. */
  #call(callee: string, signature: ts.Signature, keyword: string): void {
    const parameters = signature.getParameters()
    const declarations = parameters
      .map(parameter => parameter.valueDeclaration)
      .filter((declaration): declaration is ts.ParameterDeclaration => declaration !== undefined && ts.isParameter(declaration))
    // A rest parameter, or one declared otherwise (a JSDoc signature), isn't called.
    if (declarations.length !== parameters.length || declarations.some(declaration => declaration.dotDotDotToken !== undefined)) return
    const required = declarations.filter(declaration => !this.#checker.isOptionalParameter(declaration)).length
    const values = parameters.map(parameter => {
      const type = this.#typeOf(parameter)
      return type ? this.#declare(this.#text(type)) : 'undefined'
    })
    const result = this.#text(signature.getReturnType())
    const counts = required < values.length ? [required, values.length] : [values.length]
    for (const count of counts) {
      this.lines.push(`const ${this.#name()}: ${result} = ${keyword}${callee}(${values.slice(0, count).join(', ')})`)
    }
  }

  /** A declared constant of type `text`, by its name. */
  #declare(text: string): string {
    const name = this.#name()
    this.lines.push(`declare const ${name}: ${text}`)
    return name
  }

  #typeOf(symbol: ts.Symbol): ts.Type | undefined {
    const declaration = symbol.valueDeclaration ?? symbol.declarations?.[0]
    return declaration && this.#checker.getTypeOfSymbolAtLocation(symbol, declaration)
  }

  #text(type: ts.Type): string {
    return this.#checker.typeToString(type, undefined, FORMAT)
  }

  #name(): string {
    return `use${this.#count++}`
  }
}

/** What api-compatibility says of a pair of extractions: how many entities changed, and each change's level by its ID. */
export interface Verdict {
  readonly changed: number
  readonly levels: Record<string, string>
}

const runtime = createRulesRuntime()
const rules = new Uint8Array(
  readFileSync(new URL('../../../comparators/api-compatibility/api-compatibility.comparator.yaml', import.meta.url)),
)

/** api-compatibility's verdict on `before` and `after`, run in the rules interpreter as hosts run it. */
export async function verdict(before: Extraction, after: Extraction): Promise<Verdict> {
  const output: unknown = await runtime.compare(rules, {protocolVersion: 0, before, after, baseline: {}, options: {}})
  const changes = field(field(field(output, 'metadata'), 'compatibility'), 'changes')
  const levels: Record<string, string> = {}
  for (const [id, change] of typeof changes === 'object' && changes !== null ? Object.entries(changes) : []) {
    const level = field(change, 'level')
    if (typeof level === 'string') levels[id] = level
  }
  const listed = field(output, 'changes')
  return {changed: Array.isArray(listed) ? listed.length : 0, levels}
}

/** `value[key]` when `value` is an object, or nothing. */
function field(value: unknown, key: string): unknown {
  if (typeof value !== 'object' || value === null) return undefined
  const found: unknown = Reflect.get(value, key)
  return found
}
