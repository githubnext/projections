// Where a module specifier would resolve by configuration, as the repository names it: a tsconfig's `paths` targets and
// a manifest's `imports` targets, under the precedence TypeScript gives them, never by a host path.
import path from 'node:path'
import type ts from 'typescript'
import type {AmbientFiles} from './missing-ambient.js'
import {importedModule} from './printing.js'

/**
 * The pattern that decides where a specifier resolves, as TypeScript and Node pick it: one equal to it, else the
 * matching one with a `*` whose prefix is longest, or nothing.
 */
function matchingPattern(patterns: readonly string[], name: string): string | undefined {
  const prefix = (pattern: string): number => (pattern.includes('*') ? pattern.indexOf('*') : Number.POSITIVE_INFINITY)
  const matching = patterns.filter(pattern => {
    const [before = '', after = ''] = pattern.split('*')
    if (!pattern.includes('*')) return name === pattern
    else return name.startsWith(before) && name.endsWith(after) && name.length >= before.length + after.length
  })
  return matching.toSorted((a, b) => prefix(b) - prefix(a))[0]
}

/**
 * Where the nearest manifest's `imports` sends a `#` specifier (`#api` to `./src/api.ts`), every target under any
 * condition, in order, or none.
 */
function importsTargets(files: AmbientFiles, from: string, name: string): string[] {
  if (!name.startsWith('#')) return []
  for (let directory = path.dirname(from); files.within(directory); directory = path.dirname(directory)) {
    const text = files.lookup(path.join(directory, 'package.json'))
    if (text === undefined) continue
    const manifest: unknown = JSON.parse(text)
    const imports = typeof manifest === 'object' && manifest !== null && 'imports' in manifest ? manifest.imports : undefined
    const entries: Record<string, unknown> = typeof imports === 'object' && imports !== null ? {...imports} : {}
    const pattern = matchingPattern(Object.keys(entries), name)
    if (pattern === undefined) return []
    const [before = '', after = ''] = pattern.split('*')
    const rest = name.slice(before.length, name.length - after.length)
    return allTargets(entries[pattern]).map(target =>
      path.resolve(directory, pattern.includes('*') ? target.replaceAll('*', rest) : target),
    )
  }
  return []
}

/** Where the nearest manifest's `imports` sends a `#` specifier: its first target, or nothing. */
export const importsTarget = (files: AmbientFiles, from: string, name: string): string | undefined => importsTargets(files, from, name)[0]

/** A manifest target's paths, under every condition, in order (`{"import": "./a.ts", "require": "./a.cts"}`). */
function allTargets(value: unknown): string[] {
  if (typeof value === 'string') return [value]
  else if (Array.isArray(value)) return value.flatMap(allTargets)
  else if (typeof value === 'object' && value !== null) return Object.values(value).flatMap(allTargets)
  else return []
}

/** Where `target` is in the repository, with `/` separators, or nothing outside it, whose host path is never written. */
export function repositoryPath(files: AmbientFiles, target: string): string | undefined {
  const relative = path.relative(files.root, target)
  if (relative === '..' || relative.startsWith(`..${path.sep}`) || path.isAbsolute(relative)) return undefined
  else return relative.split(path.sep).join('/')
}

/** Where a tsconfig's `paths` sends a specifier (`@gen/aug` to `src/gen.ts`): its first target, or nothing. */
export function pathTarget(options: ts.CompilerOptions, name: string): string | undefined {
  return pathTargets(options, name)[0]
}

/**
 * Every target a tsconfig's `paths` gives a specifier, in order, under the pattern TypeScript picks: one that matches
 * it exactly, else the one with the longest prefix before its `*`.
 */
function pathTargets(options: ts.CompilerOptions, name: string): string[] {
  // Targets resolve from `baseUrl` when it's set, else from the tsconfig's directory.
  const base = options.pathsBasePath
  const directory = options.baseUrl ?? (typeof base === 'string' ? base : '.')
  const paths = options.paths ?? {}
  const pattern = matchingPattern(Object.keys(paths), name)
  if (pattern === undefined) return []
  const [before = '', after = ''] = pattern.split('*')
  const star = name.slice(before.length, name.length - after.length)
  return (paths[pattern] ?? []).map(target => path.resolve(directory, pattern.includes('*') ? target.replaceAll('*', star) : target))
}

/**
 * Every place a specifier may resolve, as the repository names them: each `paths` target in order, or every target
 * of the manifest's `imports` entry, under any condition. What it asks for where none is there, so that changing any
 * of them is seen.
 */
export function resolutionCandidates(files: AmbientFiles, file: ts.SourceFile, name: string, options: ts.CompilerOptions): string[] {
  const targets = [...pathTargets(options, name), ...importsTargets(files, file.fileName, name)]
  return targets.map(target => repositoryPath(files, target) ?? importedModule(target))
}
