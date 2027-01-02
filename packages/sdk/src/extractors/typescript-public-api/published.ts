import {SourceMap} from 'node:module'
import type * as TS from 'typescript'
import {type Entry, declarationOrigins, entrySource, programSources} from '@githubnext/projections-typescript-support/api'
import type {Analysis} from './analysis.ts'
import {DECLARATION_EMIT_OPTIONS, SOURCE_MAP_VERSION} from './constants.ts'
import {revisionHost} from './host.ts'

// The writer emits one map per source, with neither inline sources nor a map root.
function declarationMap(text: string): SourceMap {
  const payload: unknown = JSON.parse(text)
  const strings = (value: unknown): value is string[] => Array.isArray(value) && value.every(item => typeof item === 'string')
  if (
    payload === null ||
    typeof payload !== 'object' ||
    !('version' in payload) ||
    payload.version !== SOURCE_MAP_VERSION ||
    !('file' in payload) ||
    typeof payload.file !== 'string' ||
    !('sources' in payload) ||
    !strings(payload.sources) ||
    payload.sources.length > 1 ||
    !('names' in payload) ||
    !strings(payload.names) ||
    !('mappings' in payload) ||
    typeof payload.mappings !== 'string'
  ) {
    throw new Error('Incomplete declaration emit: invalid declaration map')
  }
  const {version, file, sources, names, mappings} = payload
  return new SourceMap({version, file, sources, names, mappings, sourceRoot: '', sourcesContent: []})
}

function orderedReferences(program: TS.Program): TS.ResolvedProjectReference[] {
  const ordered: TS.ResolvedProjectReference[] = []
  const visited = new Set<TS.ResolvedProjectReference>()
  function visit(ref: TS.ResolvedProjectReference | undefined) {
    if (!ref || visited.has(ref)) return
    visited.add(ref)
    ref.references?.forEach(visit)
    ordered.push(ref)
  }
  program.getResolvedProjectReferences()?.forEach(visit)
  return ordered
}

export function needsPublication(program: TS.Program): boolean {
  return !!program.getCompilerOptions().stripInternal || orderedReferences(program).some(ref => ref.commandLine.options.stripInternal)
}

/** Read declaration text at the original module identities: entry maps, packages
 * and relative imports still refer to the project's source paths. */
export function published(analysis: Analysis, selected: Entry[]): Analysis {
  const {compiler: ts, project} = analysis
  if (!project.programs.some(needsPublication)) return analysis
  const entries = selected.map(entry => entrySource(project, entry))
  const errors = [...project.errors]
  const programs = project.programs.map(program => {
    const original = program.getCompilerOptions()
    const projects = orderedReferences(program)
    const dependencies = projects.filter(ref => ref.commandLine.options.stripInternal)
    if (!original.stripInternal && !dependencies.length) return program
    const host = revisionHost(analysis, program)
    const references = program.getProjectReferences()
    const roots = {rootNames: program.getRootFileNames(), ...(references ? {projectReferences: references} : {})}
    const declarations = new Map<string, string>()
    const positions = new Map<string, SourceMap>()
    const emittedSources = new Map<string, string>()
    // A declaration may synthesize imports absent from the consumer's source graph.
    // Keep the owner's inputs even for failed emits so diagnostics remain reachable.
    const inputs = new Map<string, TS.SourceFile>()
    const sourceOf = (file: string) => program.getSourceFile(file) ?? inputs.get(file)
    const diagnostics: TS.Diagnostic[] = []
    // The reader keeps .ts paths, but module detection must see a declaration file.
    // Otherwise a NodeNext consumer can turn a producer's global script into a module.
    function parseDeclaration(file: string, text: string, language: TS.ScriptTarget | TS.CreateSourceFileOptions) {
      const options = typeof language === 'number' ? {languageVersion: language} : {...language}
      const detect = options.setExternalModuleIndicator
      if (detect) {
        options.setExternalModuleIndicator = source => {
          source.isDeclarationFile = true
          detect(source)
        }
      }
      const source = ts.createSourceFile(file, text, options, true, ts.ScriptKind.TS)
      source.isDeclarationFile = true
      return source
    }
    // A source redirect still belongs to its own project. Emit each stripping
    // dependency with its options even when only the consumer was selected.
    function collect(config: TS.CompilerOptions, files: readonly string[], refs?: readonly TS.ProjectReference[]) {
      const options: TS.CompilerOptions = {...config, ...DECLARATION_EMIT_OPTIONS, declarationMap: true, removeComments: false}
      delete options.outDir
      delete options.declarationDir
      delete options.outFile
      delete options.tsBuildInfoFile
      delete options.mapRoot
      delete options.sourceRoot
      // A consumer may already have parsed a referenced script as a module.
      // Reparse the producer's own inputs under its compiler options before emit.
      const writerHost = config === original ? host : revisionHost(analysis)
      const writer = ts.createProgram({
        rootNames: files,
        ...(refs ? {projectReferences: refs} : {}),
        options,
        // Infer downstream declarations from upstream emits, not their shadowed source bindings.
        host: declarations.size
          ? {
              ...writerHost,
              readFile: file => declarations.get(file) ?? writerHost.readFile(file),
              getSourceFile(file, language, ...rest) {
                const text = declarations.get(file)
                if (text === undefined) return writerHost.getSourceFile(file, language, ...rest)
                return parseDeclaration(file, text, language)
              },
            }
          : writerHost,
        ...(config === original && !declarations.size ? {oldProgram: program} : {}),
      })
      for (const file of files) {
        const source = writer.getSourceFile(file)
        if (source && !source.isDeclarationFile) inputs.set(source.fileName, source)
      }
      const emit = writer.emit(
        undefined,
        (file, text, _bom, _error, sources) => {
          if (sources?.length !== 1 || !sources[0]) return
          const key = sources[0].fileName
          if (file.endsWith('.map')) positions.set(key, declarationMap(text))
          else if (/\.d\.[cm]?ts$/u.test(file)) {
            declarations.set(key, text)
            emittedSources.set(file, key)
          }
        },
        undefined,
        true,
      )
      if (emit.emitSkipped && !emit.diagnostics.length) throw new Error('Incomplete declaration emit: emit skipped')
      diagnostics.push(...emit.diagnostics)
    }
    for (const {commandLine} of dependencies) {
      collect(commandLine.options, commandLine.fileNames, commandLine.projectReferences)
    }
    if (original.stripInternal) collect(original, roots.rootNames, references)
    // Handwritten declarations and non-stripping bridges also resolve imports in their own project.
    const referenced = new Map<string, TS.CompilerOptions>()
    for (const {commandLine} of projects) {
      for (const file of commandLine.fileNames) {
        const source = sourceOf(file)
        if (source) referenced.set(source.fileName, commandLine.options)
      }
    }
    const required = new Set<string>()
    const checker = program.getTypeChecker()
    // Follow the emitted surface, not imports used only inside implementations.
    const resolution: TS.ModuleResolutionHost = {...host, fileExists: (file: string) => !!sourceOf(file) || host.fileExists(file)}
    // A project redirect can serve dist/index.d.ts even when dist was never built.
    // Let fileExists consult the program before ruling out that directory.
    if (references && references.length > 0) delete resolution.directoryExists
    function include(source: TS.SourceFile) {
      if (required.has(source.fileName)) return
      required.add(source.fileName)
      const text = declarations.get(source.fileName) ?? source.text
      const info = ts.preProcessFile(text)
      for (const {fileName} of info.importedFiles) {
        const resolved = ts.resolveModuleName(
          fileName,
          source.fileName,
          referenced.get(source.fileName) ?? original,
          resolution,
          undefined,
          undefined,
          source.impliedNodeFormat,
        )
        const target = resolved.resolvedModule && sourceOf(resolved.resolvedModule.resolvedFileName)
        if (target && !program.isSourceFileFromExternalLibrary(target)) include(target)
      }
      for (const ref of info.referencedFiles) {
        // Preserved path directives name the emitted file, while the reader uses source identities.
        const path = ts.resolveTripleslashReference(ref.fileName, source.fileName)
        const target = sourceOf(emittedSources.get(path) ?? path)
        if (target) include(target)
      }
    }
    for (const entry of entries) if (entry.checker === checker) include(entry.source)
    // Diagnose global emit failures without making a source-only import a consumer-visible global.
    const reachable = new Set(required)
    // A failed global augmentation can affect callers without any import edge.
    for (const source of program.getSourceFiles()) {
      if (source.isDeclarationFile || program.isSourceFileFromExternalLibrary(source)) continue
      if (
        !ts.isExternalModule(source) ||
        source.statements.some(statement => ts.isModuleDeclaration(statement) && !!(statement.flags & ts.NodeFlags.GlobalAugmentation))
      ) {
        include(source)
      }
    }
    const fatal = diagnostics.filter(d => !d.file || required.has(d.file.fileName))
    if (fatal.length) {
      const reasons = fatal.map(d => `TS${d.code}: ${ts.flattenDiagnosticMessageText(d.messageText, ' ')}`)
      throw new Error(`Incomplete declaration emit: ${reasons.join('; ') || 'emit skipped'}`)
    }
    errors.push(...diagnostics)
    const reader = ts.createProgram({
      ...roots,
      // A removed re-export can be the only edge to another public entry.
      rootNames: [
        ...new Set([...roots.rootNames, ...[...declarations.keys()].filter(file => reachable.has(file) && !!program.getSourceFile(file))]),
      ],
      options: {...original, stripInternal: false},
      host: {
        ...host,
        readFile: file => declarations.get(file) ?? host.readFile(file),
        getSourceFile(file, language, ...rest) {
          const text = declarations.get(file)
          if (text === undefined) return host.getSourceFile(file, language, ...rest)
          const source = parseDeclaration(file, text, language)
          const map = positions.get(file)
          if (!map) throw new Error('Incomplete declaration emit: missing declaration map')
          const input = sourceOf(file)
          if (!input) throw new Error('Incomplete declaration emit: missing source')
          declarationOrigins.set(source, {
            original: input,
            locate: position => {
              const entry = map.findEntry(position.line, position.character)
              if (!('originalLine' in entry) || entry.generatedLine !== position.line) return undefined
              return {line: entry.originalLine, character: entry.originalColumn}
            },
          })
          return source
        },
      },
    })
    for (const {source, checker: owner} of project.sources) {
      if (owner !== checker) continue
      // Only implementation imports may disappear when the reader follows declarations instead.
      if (reachable.has(source.fileName) && !reader.getSourceFile(source.fileName)) {
        throw new Error('Incomplete declaration emit: missing declaration source')
      }
      if (source.isDeclarationFile || !required.has(source.fileName)) continue
      if (!original.stripInternal || referenced.has(source.fileName)) continue
      if (!declarations.has(source.fileName)) throw new Error('Incomplete declaration emit: missing source output')
    }
    return reader
  })
  // Extra reader roots keep emitted files reachable, but do not transfer their ownership.
  // Use the reader inventory for new imports and files no longer reached by their original owner.
  const readers = new Map(project.programs.map((program, index) => [program.getTypeChecker(), programs[index]]))
  const owners = new Map(project.sources.map(({source, checker}) => [source.fileName, readers.get(checker)]))
  const sources = programSources(project.root, programs).map(item => {
    const owner = owners.get(item.source.fileName)
    const source = owner?.getSourceFile(item.source.fileName)
    return owner && source ? {source, checker: owner.getTypeChecker()} : item
  })
  return {
    ...analysis,
    project: {
      ...project,
      programs,
      sources,
      errors,
    },
  }
}
