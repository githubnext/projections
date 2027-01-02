// The TypeScript API extractor's model of the examined project (`Project`, its `Package`s) and the leaf helpers every
// step shares: native and repository paths, protocol prose, IDs and their order, the definition's inputs and evidence.
import path from 'node:path'
import type ts from 'typescript'
import type {Evidence, Json} from '../types.js'
import {compareIds} from '../values.js'
import type {ExtractorContext, RevisionReader} from '../shared.js'

/** A package of the project: its name, its directory (relative to the project) and its manifest. */
export interface Package {
  name: string
  directory: string
  manifest: Record<string, unknown>
}
/** Only declaration views generated in this run have a project-local origin. */
export const declarationOrigins = new WeakMap<
  ts.SourceFile,
  {
    original: ts.SourceFile
    locate: (position: ts.LineAndCharacter) => ts.LineAndCharacter | undefined
  }
>()

export function sourcePosition(node: ts.Node) {
  const source = node.getSourceFile()
  const position = source.getLineAndCharacterOfPosition(node.getStart(source))
  const origin = declarationOrigins.get(source)
  return origin ? origin.locate(position) : position
}

/** TypeScript compiler state and shared input model for API extraction steps. */
export interface Project {
  context: ExtractorContext
  root: string
  texts: Map<string, string>
  packages: Package[]
  programs: ts.Program[]
  /** The programs' errors, judged once the public API is known. */
  errors: ts.Diagnostic[]
  sources: {source: ts.SourceFile; checker: ts.TypeChecker}[]
  /** The compiler's declaration library directory. */
  libraries: string
  /**
   * The text of `file` (an absolute path) as the analysis read it, from memory: a revision file, an installed
   * package's file or one of the compiler's libraries; none for a file it didn't read. It never reads the disk.
   */
  read: (file: string) => string | undefined
  /**
   * Where the analysis found `file` (an absolute path) when it read it through a link inside the repository (a
   * workspace package under `node_modules`), from the links it recorded; otherwise `file` itself. It never reads the
   * disk.
   */
  realpath: (file: string) => string
  /**
   * The files the analysis read under a directory that a tsconfig's `include`, `exclude` and extensions select, as it
   * read the project's tsconfig files (a `ParseConfigHost`'s `readDirectory`). It never reads the disk.
   */
  readDirectory: ts.ParseConfigHost['readDirectory']
  /**
   * The reader the analysis read the revision's own files through, and that a program built over it reads them through
   * too: only those the revision lists or declares as build outputs, within the scope, never through a link.
   */
  reader: RevisionReader
}
export const sourceExtension = /\.[cm]?[jt]sx?$/u
/** Convert a native filesystem path to POSIX separators. */
export const slash = (value: string): string => value.split(path.sep).join('/')
/** Raw tool text (compiler diagnostics) as protocol prose: backticks and backslashes escaped. */
export const escape = (text: string): string => text.replaceAll(/[\\\x60]/gu, character => `\\${character}`)
/** `text` as an inline code span of protocol prose (see the contracts' text with inline code). */
export const code = (text: string): string => `\`${escape(text)}\``
/** TypeScript spells file names with `/` on every platform; this is the native path. */
export const native = (fileName: string): string => path.resolve(fileName)
/** Encode identifier parts into a stable colon-delimited ID. */
export const id = (...parts: string[]): string => parts.map(encodeURIComponent).join(':')
/** A member's ID: its parent's, as it is, then its own parts encoded, so the parent's ID isn't encoded a second time. */
export const child = (parent: string, ...parts: string[]): string => `${parent}:${id(...parts)}`
/** Items in ID order. */
export const sort = <T extends {id: string}>(items: T[]): T[] => items.toSorted((a, b) => compareIds(a.id, b.id))
/** Read configured inputs from the projection definition. */
export const inputs = (context: ExtractorContext): Record<string, Json> => context.input.projection.definition.inputs ?? {}
/** `value` as a nonempty array of nonempty strings, or an error naming the input `label`. */
export function strings(value: unknown, label: string): string[] {
  if (!Array.isArray(value) || !value.length || value.some(item => typeof item !== 'string' || !item.trim())) {
    throw new Error(`${code(label)} must be a nonempty array of nonempty strings`)
  }
  return value as string[]
}

/** One package's `inputs.entrypoints`: each subpath with its source path, or `null`, which excludes the subpaths it owns. */
export type EntryMap = [string, string | null][]

/**
 * `inputs.entrypoints` as one `EntryMap` per package: an array's paths each under `"."` and its subpath-to-path objects
 * (so several packages can each name `"."`) as they are, or one subpath-to-path object. A subpath may map to `null`
 * instead of a path, as in `package.json` `exports`: no entry point, and the subpaths a pattern beside it would reach
 * that Node would resolve through it (`subpathKey`) are left out.
 */
export function entryMaps(explicit: unknown): EntryMap[] {
  const label = 'inputs.entrypoints'
  const file = (value: unknown): string | null => {
    if (value === null) return null
    if (typeof value !== 'string' || !value.trim()) {
      throw new Error(`${code(label)} values must be repository-relative filenames, or \`null\` to exclude a subpath`)
    }
    return value
  }
  const mapping = (value: unknown): EntryMap => {
    if (typeof value !== 'object' || value === null || Array.isArray(value)) {
      throw new Error(`${code(label)} must be an array of paths and subpath-to-path objects, or one subpath-to-path object`)
    }
    return Object.entries(value).map(([subpath, target]) => [subpath, file(target)])
  }
  return Array.isArray(explicit)
    ? explicit.map((item: unknown) => {
        if (typeof item !== 'string') return mapping(item)
        if (!item.trim()) throw new Error(`${code(label)} values must be repository-relative filenames`)
        return [['.', item]]
      })
    : [mapping(explicit)]
}

/** `inputs.entrypoints` as the `[subpath, file]` pairs that name a source, of every package (`entryMaps`). */
export function entryMappings(explicit: unknown): [string, string][] {
  const mappings = entryMaps(explicit).flatMap(map => map.filter((pair): pair is [string, string] => pair[1] !== null))
  if (!mappings.length) throw new Error(`${code('inputs.entrypoints')} must name at least one source path`)
  return mappings
}

/** Whether a filesystem error means the path does not exist. */
export const absent = (error: unknown): boolean =>
  (error as NodeJS.ErrnoException).code === 'ENOENT' || (error as NodeJS.ErrnoException).code === 'ENOTDIR'

/**
 * Where `node` is declared, as a repository-relative source. A declaration
 * outside the repository (the compiler's own `lib.*.d.ts`, wherever TypeScript
 * is installed) has no repository path: `fallback`, the in-repository
 * declaration that brings it in (a class inheriting `Error`'s members), stands
 * in, or the evidence is omitted. Host paths never reach the extraction, and
 * the working tree and a commit give the same evidence.
 */
export function evidence(project: Project, node: ts.Node, fallback?: ts.Node): Evidence[] {
  const source = node.getSourceFile()
  const relative = slash(path.relative(project.root, native(source.fileName)))
  const external =
    relative === '..' ||
    relative.startsWith('../') ||
    path.isAbsolute(relative) ||
    native(path.dirname(source.fileName)) === project.libraries
  if (external) return fallback ? evidence(project, fallback) : []
  const position = sourcePosition(node)
  if (!position) return [{kind: 'typescript', source: relative}]
  return [{kind: 'typescript', source: relative, location: {line: position.line + 1, column: position.character + 1}}]
}
