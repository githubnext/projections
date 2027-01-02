// The `printed` stage's declaration emit: a declaration-emitting twin of each program over the same source files, and
// the emitted statements that stand for a source declaration.
import type * as TypeScript from 'typescript'
import type {Api} from './api.ts'
import {DECLARATION_EMIT_OPTIONS} from './constants.ts'
import {revisionHost, type RevisionHost} from './host.ts'
import {nameOf} from './printed-names.ts'

type Node = TypeScript.Node
type Statement = TypeScript.Statement

/** A declaration's emitted statements and the declaration file they were parsed from, or none. */
export interface Emitted {
  readonly file?: TypeScript.SourceFile
  readonly nodes: Node[]
}

export class Emitter {
  readonly #ts: typeof TypeScript
  readonly #api: Api
  /** Each program's declaration-emitting twin, created once. */
  readonly #emitting = new Map<TypeScript.Program, TypeScript.Program>()
  /** The revision host for each program and its twin, created once. */
  readonly #hosts = new Map<TypeScript.Program, RevisionHost>()
  /** Each source file's emitted declaration file, parsed once. */
  readonly #emitted = new Map<string, TypeScript.SourceFile | undefined>()
  /** Each emitted declaration file's source file. */
  readonly #sources = new Map<TypeScript.SourceFile, TypeScript.SourceFile>()

  constructor(api: Api) {
    this.#api = api
    this.#ts = api.analysis.compiler
  }

  /** The statements declaration emit writes for one source declaration, found by name (and namespaces) in its file's. */
  emittedFor(declaration: TypeScript.Declaration, defaultExport = false): Emitted {
    const ts = this.#ts
    const source = declaration.getSourceFile()
    const emitted = source.isDeclarationFile ? source : this.#emittedFile(source)
    const name = nameOf(ts, declaration)
    if (!emitted || name === undefined) return {nodes: []}
    const statements = this.#scope(emitted, ts.isVariableDeclaration(declaration) ? declaration.parent.parent : declaration)
    if (!statements) return {nodes: []}
    if (defaultExport && source.isDeclarationFile && ts.isVariableDeclaration(declaration)) {
      const assignment = statements.find(
        item => ts.isExportAssignment(item) && !item.isExportEquals && ts.isIdentifier(item.expression) && item.expression.text === name,
      )
      if (assignment && ts.isExportAssignment(assignment)) {
        return {file: emitted, nodes: [...statements.flatMap(item => this.#matching(item, declaration, name, statements)), assignment]}
      }
    }
    return {file: emitted, nodes: statements.flatMap(item => this.#matching(item, declaration, name, statements))}
  }

  /**
   * The file a module specifier in an emitted declaration file names, resolved from that file's source as its program
   * resolves it, through the program's {@link RevisionHost}: against what the analysis read and the revision's own
   * files, never the disk beyond them; none when it doesn't resolve.
   */
  resolve(specifier: string, emitted: TypeScript.SourceFile): string | undefined {
    const ts = this.#ts
    const source = this.#sources.get(emitted) ?? emitted
    const program = this.#api.analysis.project.programs.find(candidate => candidate.getSourceFile(source.fileName) === source)
    if (!program) return undefined
    const options = program.getCompilerOptions()
    const mode = source.impliedNodeFormat
    return ts.resolveModuleName(specifier, source.fileName, options, this.#hostFor(program), undefined, undefined, mode).resolvedModule
      ?.resolvedFileName
  }

  /** The revision host for programs built over `program`, created once. */
  #hostFor(program: TypeScript.Program): RevisionHost {
    let host = this.#hosts.get(program)
    if (!host) this.#hosts.set(program, (host = revisionHost(this.#api.analysis, program)))
    return host
  }

  /** The statements of `emitted` in the namespaces around `statement`, or none when emit left one out. */
  #scope(emitted: TypeScript.SourceFile, statement: Node): readonly Statement[] | undefined {
    const ts = this.#ts
    const scopes: string[] = []
    for (let cursor = statement.parent as Node | undefined; cursor && !ts.isSourceFile(cursor); cursor = cursor.parent) {
      if (ts.isModuleDeclaration(cursor)) scopes.unshift(cursor.name.text)
    }
    let statements: readonly Statement[] = emitted.statements
    for (const scope of scopes) {
      const block = statements.find(
        (item): item is TypeScript.ModuleDeclaration => ts.isModuleDeclaration(item) && item.name.text === scope,
      )
      if (!block?.body || !ts.isModuleBlock(block.body)) return undefined
      statements = block.body.statements
    }
    return statements
  }

  /** An emitted statement standing for `declaration`: same kind and name; a variable narrowed to its own declarator. */
  #matching(item: Statement, declaration: TypeScript.Declaration, name: string, siblings: readonly Statement[]): Node[] {
    const ts = this.#ts
    if (ts.isVariableDeclaration(declaration)) {
      if (!ts.isVariableStatement(item)) return []
      const own = item.declarationList.declarations.filter(each => ts.isIdentifier(each.name) && each.name.text === name)
      if (!own.length) return []
      if (own.length === item.declarationList.declarations.length) return [item]
      return [ts.factory.updateVariableStatement(item, item.modifiers, ts.factory.updateVariableDeclarationList(item.declarationList, own))]
    }
    if (ts.isExportAssignment(declaration)) {
      if (!ts.isExportAssignment(item)) return []
      // `export default <expression>` is emitted as `declare const _default: T; export default _default;`.
      const target = ts.isIdentifier(item.expression) ? item.expression.text : undefined
      const helper = siblings.filter(
        each =>
          ts.isVariableStatement(each) && each.declarationList.declarations.some(d => ts.isIdentifier(d.name) && d.name.text === target),
      )
      return [...helper, item]
    }
    if (item.kind !== declaration.kind) return []
    return nameOf(ts, item) === name ? [item] : []
  }

  #emittedFile(source: TypeScript.SourceFile): TypeScript.SourceFile | undefined {
    if (source.isDeclarationFile) return source
    const key = source.fileName
    if (this.#emitted.has(key)) return this.#emitted.get(key)
    const program = this.#api.analysis.project.programs.find(candidate => candidate.getSourceFile(key) === source)
    let text: string | undefined
    const target = program && this.#emittingFor(program).getSourceFile(key)
    if (program && target) {
      const write = (file: string, data: string) => {
        if (/\.d\.[cm]?ts$/u.test(file)) text = data
      }
      this.#emittingFor(program).emit(target, write, undefined, true)
    }
    const parsed = text === undefined ? undefined : this.#ts.createSourceFile(`${key}.d.ts`, text, this.#ts.ScriptTarget.Latest, true)
    this.#emitted.set(key, parsed)
    if (parsed) this.#sources.set(parsed, source)
    return parsed
  }

  /**
   * A twin of `program` that emits declarations, over the same source files: the project may not emit, or may emit
   * JavaScript. It is built on the program's {@link RevisionHost}, so it reads nothing the analysis and the request
   * don't allow. Emitting writes nothing; the text is read from the callback.
   */
  #emittingFor(program: TypeScript.Program): TypeScript.Program {
    const existing = this.#emitting.get(program)
    if (existing) return existing
    const ts = this.#ts
    const options: TypeScript.CompilerOptions = {...program.getCompilerOptions(), ...DECLARATION_EMIT_OPTIONS}
    delete options.outFile
    delete options.outDir
    delete options.declarationDir
    delete options.tsBuildInfoFile
    const references = program.getProjectReferences()
    const emitting = ts.createProgram({
      rootNames: program.getRootFileNames(),
      options,
      host: this.#hostFor(program),
      oldProgram: program,
      ...(references ? {projectReferences: references} : {}),
    })
    this.#emitting.set(program, emitting)
    return emitting
  }
}
