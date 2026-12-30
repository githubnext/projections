// The compiler host for every program typescript-public-api builds once its analysis has run (the `printed` stage's
// declaration-emitting twin, and its module resolution), and for a stage of a team's own that builds one: it reads
// what the analysis already read, and the revision's own files through the request, and nothing else.
import path from 'node:path'
import type * as TypeScript from 'typescript'
import {Request} from '../../extractor/request.ts'
import type {Analysis} from './analysis.ts'

/** A byte order mark, which the compiler drops from a file it reads, as the analysis does. */
const BYTE_ORDER_MARK = '\uFEFF'

/**
 * Why a {@link RevisionHost} serves a file:
 * - `library`: one of the compiler's own declaration libraries (`lib.*.d.ts`), which every program is checked against.
 * - `analysis`: a file the analysis already read: a source, manifest or tsconfig of the revision, or a file of an
 *   installed package the project's modules resolve to. It is served from memory, as the analysis read it.
 * - `revision`: another of the revision's own files, read through the request as `Request.readText` reads it.
 */
export type Served = 'library' | 'analysis' | 'revision'

/**
 * A TypeScript compiler host confined to the examined revision, for a program built over an analysis's programs:
 * create one with {@link revisionHost} and pass it to `ts.createProgram` (with the analysis's program as `oldProgram`)
 * and to `ts.resolveModuleName`. It never reads the disk for the compiler, and never through a link: it serves
 * - the analysis program's own source files, the same objects, so a program built on them shares their nodes;
 * - every text the analysis read, from memory (its {@link Served} is `analysis`, or `library` for the compiler's own
 *   declaration libraries, which every program is checked against). Besides the revision's sources, manifests and
 *   tsconfig files, that is the installed packages the project's modules resolve, from the revision's `node_modules`
 *   or the checkout's, whose types the published API names. The analysis followed a link only while it stayed inside
 *   the repository (or, for an installed package, the checkout), and fails on one that leaves it;
 * - and any other file of the revision the request's reader reads (`revision`): one of the revision's own files or a
 *   build output the definition declares, within the declared scope, with no link on its way, and from the runner's
 *   link-free copy when the definition declares one. Without the runner's request (`context.request`, which the
 *   helper and `run` give), only the files the context lists (`context.files`) are the revision's own.
 *
 * Everything else is absent: a file the analysis didn't read under `node_modules` or outside the repository (an
 * ancestor's `node_modules/@types`, say), one Git ignores that isn't a declared build output (a stale `dist`), one
 * outside the scope and any path through a link. A directory exists only when it holds a file the host serves, and a
 * tsconfig's `include` lists only files the analysis read. A referenced project's sources stand in for its
 * declarations, as in the analysis, so project references resolve without its build. The host writes nothing: give
 * `emit` a `writeFile` callback.
 */
export interface RevisionHost extends TypeScript.CompilerHost {
  /** Why the host serves `file` (an absolute path), or `undefined` when it refuses it. */
  served: (file: string) => Served | undefined
  /** Whether `directory` holds a file the host serves. */
  directoryExists: (directory: string) => boolean
  /** The names of the folders in `directory` that hold a file the host serves. */
  getDirectories: (directory: string) => string[]
  /** Always true: a referenced project's sources stand in for its declarations, as in the analysis. */
  useSourceOfProjectReferenceRedirect: () => boolean
}

/** Whether `relative`, a path from the project's directory, stays in it. */
function inside(relative: string): boolean {
  return relative !== '..' && !relative.startsWith(`..${path.sep}`) && !path.isAbsolute(relative)
}

/** Every directory from `file`'s up to `root`, `root` included; none when `file` is outside it. */
function ancestors(file: string, root: string): string[] {
  const found: string[] = []
  for (let directory = path.dirname(file); inside(path.relative(root, directory)); directory = path.dirname(directory)) {
    found.push(directory)
    if (directory === root) break
  }
  return found
}

/**
 * A compiler host over `analysis` that serves only what a {@link RevisionHost} says: what the analysis read, and the
 * revision's own files through the request. Pass the analysis program a new program is built over as `program`, so the
 * new program gets that program's source files themselves. Make one per program, and reuse it.
 */
export function revisionHost(analysis: Analysis, program?: TypeScript.Program): RevisionHost {
  const ts = analysis.compiler
  const {project} = analysis
  const root = path.resolve(project.root)
  const libraries = path.resolve(project.libraries)
  // Name handling, line endings and where the libraries are come from the compiler's own host, which reads nothing
  // for them, so this host names files as the analysis's host does.
  const names = ts.createCompilerHost({})
  let reader: Request | undefined
  /** The request's reader, as the runner sent the request when the helper kept it. */
  const request = (): Request => (reader ??= new Request(project.context.request ?? project.context.input))
  // Without the runner's request (a context built by hand), the files the context lists are the revision's own, as
  // the analysis took them: its `input` may list none, and the reader would then take every file on disk for one.
  const contextFiles = project.context.request ? undefined : new Set(project.context.files)
  /** Whether `relative` may be one of the revision's own files: always, with the runner's request, whose reader decides. */
  const ownFile = (relative: string): boolean => !contextFiles || contextFiles.has(relative)
  /** The project-relative, `/`-separated path of `file`, or none outside the project's directory. */
  const relativeOf = (file: string): string | undefined => {
    const relative = path.relative(root, file)
    return inside(relative) ? relative.split(path.sep).join('/') : undefined
  }
  const revisionTexts = new Map<string, string | undefined>()
  /** `file` read through the request's reader: absent wherever the reader refuses it, or it isn't a file there. */
  const revisionText = (file: string): string | undefined => {
    if (revisionTexts.has(file)) return revisionTexts.get(file)
    const relative = relativeOf(file)
    let text: string | undefined
    try {
      if (relative !== undefined && ownFile(relative) && request().exists(relative) && !request().isDir(relative)) {
        const read = request().readText(relative)
        text = read.startsWith(BYTE_ORDER_MARK) ? read.slice(BYTE_ORDER_MARK.length) : read
      }
    } catch {
      // Outside the scope, through a link, or not one of the revision's files: refused, so absent.
    }
    revisionTexts.set(file, text)
    return text
  }
  /** What the analysis read of `file`: its program's source file, or the text in memory. */
  const analyzed = (file: string): string | undefined => program?.getSourceFile(file)?.text ?? project.read(file)
  const served = (name: string): Served | undefined => {
    const file = path.resolve(name)
    if (analyzed(file) !== undefined) {
      if (path.dirname(file) === libraries) return 'library'
      else return 'analysis'
    } else if (revisionText(file) !== undefined) return 'revision'
    else return undefined
  }
  const text = (name: string): string | undefined => {
    const file = path.resolve(name)
    return analyzed(file) ?? revisionText(file)
  }
  let known: Set<string> | undefined
  /**
   * The directories holding a file the analysis read, up to the project's directory. The analysis knows every file it
   * read by a path under that directory, an installed package it read from the checkout too (by where the revision
   * would hold it, `node_modules/…`), so none is left out; the compiler's libraries are the one directory outside it.
   */
  const analyzedDirectories = (): Set<string> => {
    known ??= new Set([...project.texts.keys()].flatMap(file => ancestors(path.resolve(file), root)))
    return known
  }
  let listed: Set<string> | undefined
  /** The directories holding the revision's own files within the scope, as the request (or the context) lists them. */
  const revisionDirectories = (): Set<string> => {
    if (!listed) {
      try {
        const files = contextFiles ? [...contextFiles] : request().files()
        listed = new Set(files.flatMap(file => ancestors(path.join(root, ...file.split('/')), root)))
      } catch {
        listed = new Set()
      }
    }
    return listed
  }
  const directoryExists = (name: string): boolean => {
    const directory = path.resolve(name)
    return directory === libraries || analyzedDirectories().has(directory) || revisionDirectories().has(directory)
  }
  const getDirectories = (name: string): string[] => {
    const directory = path.resolve(name)
    const children = [...analyzedDirectories(), ...revisionDirectories()].filter(child => path.dirname(child) === directory)
    return [...new Set(children.map(child => path.basename(child)))].toSorted()
  }
  const parsed = new Map<string, TypeScript.SourceFile>()
  const getSourceFile = (
    name: string,
    language: TypeScript.ScriptTarget | TypeScript.CreateSourceFileOptions,
  ): TypeScript.SourceFile | undefined => {
    const own = program?.getSourceFile(name)
    if (own) return own
    const content = text(name)
    if (content === undefined) return undefined
    const version = typeof language === 'object' ? `${language.languageVersion}:${language.impliedNodeFormat ?? ''}` : String(language)
    const key = `${path.resolve(name)}\0${version}`
    let source = parsed.get(key)
    if (!source) parsed.set(key, (source = ts.createSourceFile(name, content, language, true)))
    return source
  }
  return {
    served,
    fileExists: name => served(name) !== undefined,
    readFile: text,
    directoryExists,
    getDirectories,
    realpath: name => project.realpath(path.resolve(name)),
    readDirectory: (...args) => [...project.readDirectory(...args)],
    getSourceFile,
    getCurrentDirectory: () => root,
    getDefaultLibFileName: options => names.getDefaultLibFileName(options),
    getDefaultLibLocation: () => names.getDefaultLibLocation?.() ?? libraries,
    getCanonicalFileName: name => names.getCanonicalFileName(name),
    useCaseSensitiveFileNames: () => names.useCaseSensitiveFileNames(),
    getNewLine: () => names.getNewLine(),
    useSourceOfProjectReferenceRedirect: () => true,
    // The compiler's own host traces to stdout, which carries only the extraction.
    trace: message => {
      process.stderr.write(`${message}\n`)
    },
    writeFile: () => {
      throw new Error('A revision host writes nothing: give emit a writeFile callback')
    },
  }
}
