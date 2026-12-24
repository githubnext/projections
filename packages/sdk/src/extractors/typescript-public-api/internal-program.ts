import type * as ts from 'typescript'
import {Api} from './api.ts'
import {stripsInternal} from './internal.ts'
import {Emitter} from './printed-emit.ts'
/** Ask the compiler to bind the declarations consumers see. Reuse the original paths for module resolution,
 * including in-memory revisions, and never write outputs. Only programs with affected exports need a twin. */
export function publishedApi(api: Api, affected: ReadonlySet<ts.TypeChecker>): Api {
  const {project, compiler} = api.analysis
  const emitter = new Emitter(api)
  const twins = new Map<ts.TypeChecker, ts.Program>()
  const programs = project.programs.map(program => {
    const checker = program.getTypeChecker()
    if (!affected.has(checker)) return program
    const options = program.getCompilerOptions()
    const base = compiler.createCompilerHost(options, true)
    const host = {
      ...base,
      useSourceOfProjectReferenceRedirect: () => true,
      getCurrentDirectory: () => program.getCurrentDirectory(),
      fileExists: file => program.getSourceFile(file) !== undefined || base.fileExists(file),
      readFile: file => program.getSourceFile(file)?.text ?? base.readFile(file),
      getSourceFile(file, version, onError, create) {
        const source = program.getSourceFile(file)
        if (!source) return base.getSourceFile(file, version, onError, create)
        if (source.isDeclarationFile || !source.text.includes('@internal') || !stripsInternal(api, checker, source)) return source
        const emitted = emitter.emittedFile(source)
        if (!emitted) return source
        return compiler.createSourceFile(file, emitted.text, version, true, compiler.ScriptKind.TS)
      },
    } satisfies ts.CompilerHost & {useSourceOfProjectReferenceRedirect: () => boolean}
    const references = program.getProjectReferences()
    const twin = compiler.createProgram({
      rootNames: program.getRootFileNames(),
      options,
      host,
      oldProgram: program,
      ...(references ? {projectReferences: references} : {}),
    })
    twins.set(checker, twin)
    return twin
  })
  const sources = project.sources.map(item => {
    const twin = twins.get(item.checker)
    const source = twin?.getSourceFile(item.source.fileName)
    if (!twin || !source) return item
    return {source, checker: twin.getTypeChecker()}
  })
  const published = new Api({...api.analysis, project: {...project, programs, sources}})
  published.entries = api.entries
  return published
}

/** Compare every condition after emit if any variant could change, including the one drawn first. */
export function variantIds(api: Api): Set<string> {
  const ids = new Set<string>()
  const flags = api.analysis.compiler.SymbolFlags
  const variants = new Set(
    api.exports.filter(item => api.declaration(item.id)?.exported.entry !== item.entry && api.has(item.id)).map(item => item.id),
  )
  for (const {id, checker, symbol} of api.exports) {
    if (!variants.has(id) || !symbol || ids.has(id)) continue
    // A variant can inherit its entire constructor from a separate source file.
    const pending = [symbol]
    const seen = new Set<ts.Symbol>()
    for (const current of pending) {
      if (seen.has(current)) continue
      seen.add(current)
      if (
        current.declarations?.some(
          node => node.getSourceFile().text.includes('@internal') && stripsInternal(api, checker, node.getSourceFile()),
        )
      ) {
        ids.add(id)
        break
      }
      if (current.flags & (flags.Class | flags.Interface)) {
        for (const base of checker.getDeclaredTypeOfSymbol(current).getBaseTypes() ?? []) {
          // An intersection returned by a mixin can have no symbol of its own.
          for (const part of base.isIntersection() ? base.types : [base]) {
            const baseSymbol = part.getSymbol()
            if (baseSymbol) pending.push(baseSymbol)
          }
        }
      }
    }
  }
  return ids
}
