// The release version (docs/maintainers/releasing.md). Everything that ships, or that something shipped depends on, is
// in `packages/` (CONTRIBUTING.md#layout), and all of it releases together at one version: the Cargo workspace's
// `[workspace.package] version`, which every crate in `packages/` inherits, and the version of every npm workspace in
// `packages/`. Workspaces and crates elsewhere (`tools/`, `examples/`) are never released: they stay private at 0.0.0.
// Workspaces and crates depend on each other at exact versions, and both lockfiles record them. The workspaces and
// crates come from the root package.json's `workspaces` and Cargo.toml's `members`, and the Python packages from the
// `pyproject.toml` manifests `.sdks/` names and the distributions of the Python libraries `.built-ins/` declares, so
// nothing here lists paths.
import {existsSync, readdirSync} from 'node:fs'
import {join} from 'node:path'
import {parse} from 'yaml'
import {cargoMembers, npmWorkspaces} from './packages.ts'
import {readText} from './repo.ts'
import {arrayOf, either, isRecord, isString, optional, parseJson, recordOf, shape} from './guards.ts'

/** The version of everything that is never released. */
export const unreleasedVersion = '0.0.0'

/** A release version: `MAJOR.MINOR.PATCH`, optionally with a prerelease (`0.2.0-beta.1`). */
const versionPattern = /^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/u

export interface VersionProblem {
  file: string
  line?: number
  message: string
}

/** Whether the workspace or crate at `path` (relative to the root, POSIX) is released. */
export const isReleased = (path: string): boolean => path.startsWith('packages/')

export const isVersion = (text: string): boolean => versionPattern.test(text)

/** The version a release tag names: `v0.1.0` is 0.1.0. Anything else is not a release tag. */
export function tagVersion(tag: string): string | undefined {
  const version = tag.startsWith('v') ? tag.slice(1) : undefined
  return version && isVersion(version) ? version : undefined
}

export const lineOf = (text: string, index: number) => text.slice(0, index).split('\n').length

/** `text` as a regular expression that matches it literally. */
const regexLiteral = (text: string) => text.replace(/[\\^$.*+?()[\]{}|/-]/gu, '\\$&')

/** The body of the TOML table `[name]`: from its header to the next header. */
export function table(text: string, name: string): {start: number; body: string} | undefined {
  const header = new RegExp(`^\\[${regexLiteral(name)}\\][ \\t]*$`, 'm').exec(text)
  if (!header) return undefined
  const start = header.index + header[0].length
  const next = /^\[/mu.exec(text.slice(start))
  return {start, body: text.slice(start, next ? start + next.index : undefined)}
}

/** `version = "…"` in a TOML table body: its value and index in the file, or `inherited` for `version.workspace = true`. */
export function tableVersion(text: string, name: string): {value: string; index: number} | 'inherited' | undefined {
  const found = table(text, name)
  if (!found) return undefined
  if (/^version\.workspace\s*=\s*true\s*$/mu.test(found.body)) return 'inherited'
  const match = /^version\s*=\s*"([^"]*)"/mu.exec(found.body)
  const value = match?.[1]
  return match && value !== undefined ? {value, index: found.start + match.index} : undefined
}

export interface Crate {
  path: string
  file: string
  name: string
  text: string
  version: string | undefined
  released: boolean
}
export interface Workspace {
  path: string
  file: string
  name: string
  manifest: Record<string, unknown>
  text: string
  released: boolean
}

export const dependencyFields = ['dependencies', 'devDependencies', 'peerDependencies', 'optionalDependencies'] as const

/** Inline-table dependencies with a path and a version requirement: `name = { path = "…", version = "…" }`. */
export const pathDependencies = (text: string) =>
  [...text.matchAll(/^\s*([\w-]+)\s*=\s*\{[^}\n]*\bpath\s*=\s*"[^"]+"[^}\n]*\}/gmu)].flatMap(match => {
    const requirement = /\bversion\s*=\s*"([^"]*)"/u.exec(match[0])
    const [name, range] = [match[1], requirement?.[1]]
    return requirement && name !== undefined && range !== undefined
      ? [{name, requirement: range, index: match.index + requirement.index}]
      : []
  })

/** `[[package]]` entries of Cargo.lock without a source: the workspace's own crates. */
export function lockedCrates(text: string) {
  let offset = 0
  return text.split(/^(?=\[\[package\]\])/mu).flatMap(block => {
    const start = offset
    offset += block.length
    const name = /^name = "([^"]+)"$/mu.exec(block)?.[1]
    const version = /^version = "([^"]+)"$/mu.exec(block)
    const value = version?.[1]
    if (!block.startsWith('[[package]]') || !name || !version || value === undefined || /^source = /mu.test(block)) return []
    return [{name, version: value, index: start + version.index}]
  })
}

/** A Python package in `packages/`: its `pyproject.toml`, and the `[project] version` in it. */
export interface PythonPackage {
  file: string
  text: string
  version: {value: string; index: number} | undefined
}

export interface Release {
  /** The Cargo workspace's version. */
  version: string | undefined
  crates: Crate[]
  workspaces: Workspace[]
  python: PythonPackage[]
}

const isSdkDeclaration = shape({manifest: optional(isString)})

/** The `pyproject.toml` of each extractor SDK (`.sdks/`) that names one as its manifest. */
function sdkManifests(root: string): string[] {
  const directory = join(root, '.sdks')
  if (!existsSync(directory)) return []
  return readdirSync(directory)
    .filter(name => name.endsWith('.yaml'))
    .toSorted()
    .flatMap(name => {
      const declared: unknown = parse(readText(root, `.sdks/${name}`) ?? '')
      const file = isSdkDeclaration(declared) ? declared.manifest : undefined
      return file?.endsWith('pyproject.toml') ? [file] : []
    })
}

const isBuiltInDeclaration = shape({parts: optional(recordOf(shape({library: optional(either(isString, arrayOf(isString)))})))})

/**
 * The `pyproject.toml` of each distribution that ships a Python library a built-in declares (`.built-ins/`): the nearest
 * one above a library that is a package (it has an `__init__.py`).
 */
function builtInDistributions(root: string): string[] {
  const directory = join(root, '.built-ins', 'extractors')
  if (!existsSync(directory)) return []
  const libraries = readdirSync(directory)
    .filter(name => name.endsWith('.yaml'))
    .toSorted()
    .flatMap(name => {
      const declared: unknown = parse(readText(root, `.built-ins/extractors/${name}`) ?? '')
      if (!isBuiltInDeclaration(declared)) return []
      return Object.values(declared.parts ?? {}).flatMap(part => [part.library ?? []].flat())
    })
  return libraries.flatMap(library => {
    if (readText(root, `${library}/__init__.py`) === undefined) return []
    const parts = library.split('/')
    for (let length = parts.length - 1; length > 0; length--) {
      const file = `${parts.slice(0, length).join('/')}/pyproject.toml`
      if (readText(root, file) !== undefined) return [file]
    }
    return []
  })
}

/**
 * The Python packages that release: each `pyproject.toml` in `packages/` an extractor SDK (`.sdks/`) names as its
 * manifest, or that ships a built-in's Python library (`.built-ins/`).
 */
export function pythonPackages(root: string): PythonPackage[] {
  const files = [...new Set([...sdkManifests(root), ...builtInDistributions(root)])]
  return files.flatMap(file => {
    if (!isReleased(file)) return []
    const text = readText(root, file)
    if (text === undefined) return []
    const version = tableVersion(text, 'project')
    return [{file, text, version: typeof version === 'object' ? version : undefined}]
  })
}

/** The release version in a Cargo.toml's text: its `[workspace.package] version`. */
export function cargoVersion(cargo: string): string | undefined {
  const workspaceVersion = tableVersion(cargo, 'workspace.package')
  return typeof workspaceVersion === 'object' ? workspaceVersion.value : undefined
}

export function readRelease(root: string): Release {
  const version = cargoVersion(readText(root, 'Cargo.toml') ?? '')
  const crates = cargoMembers(root).flatMap(path => {
    const file = `${path}/Cargo.toml`
    const text = readText(root, file) ?? ''
    const name = /\[package\][^[]*?\bname\s*=\s*"([^"]+)"/u.exec(text)?.[1]
    if (!name) return []
    const own = tableVersion(text, 'package')
    return [{path, file, name, text, version: own === 'inherited' ? version : own?.value, released: isReleased(path)}]
  })
  const workspaces = npmWorkspaces(root).flatMap(path => {
    const file = `${path}/package.json`
    const text = readText(root, file)
    if (text === undefined) return []
    const manifest = parseJson(text, isRecord, file)
    return [{path, file, name: String(manifest.name), manifest, text, released: isReleased(path)}]
  })
  return {version, crates, workspaces, python: pythonPackages(root)}
}
