// The decomposable built-ins check's names and limits, and its first check: a built-in's library is public API.
import {goDeclarations, goModule, goPackage} from './sources.mjs'

export const registryFile = '.built-ins.yaml'
export const design = 'docs/design/decomposable-built-ins.md'

/** The module path a Go module in `directory` (repository-relative) must have for `go get` to resolve it. */
export const goModulePrefix = 'github.com/githubnext/projections'
/** The public Go SDK module: any of its packages but `internal` and `cmd` ones is public API. */
export const goSdkModule = `${goModulePrefix}/packages/extractors/sdk-go`
/** The public Rust SDK crate, and the npm package that publishes the TypeScript SDKs. */
export const rustSdk = 'packages/extractors/sdk'
export const npmSdk = '@githubnext/projections-sdk'
export const firstPartyScope = '@githubnext/projections-'

/** A built-in's own code stays a composition: at most this many code lines per entry file, tests excluded. */
export const entryLineCeiling = 300

/** The README heading every decomposed built-in documents its extension point under. */
export const extendingHeading = /^##\s+Extending\b/mu
// The four checks.

export const languages = {go: '.go', rust: '.rs'}
export const scriptFile = /\.[cm]?[jt]sx?$/u

/** What a declared library is, by what is at its path: a Go package, a Rust crate or an SDK export. */
export function libraryKind(repo, library) {
  if (library.startsWith('@')) return 'npm'
  if (repo.read(`${library}/Cargo.toml`) !== undefined) return 'rust'
  if ((repo.list(library) ?? []).some(name => name.endsWith(languages.go) && !name.endsWith('_test.go'))) return 'go'
  return undefined
}

/** The Go import path of a library package directory, or undefined outside a module. */
export function goImportPath(repo, directory) {
  const module = goModule(repo, directory)
  if (!module?.path) return undefined
  return directory === module.directory ? module.path : `${module.path}/${directory.slice(module.directory.length + 1)}`
}

/** (a): problems with one declared library, which must be public API. */
export function libraryProblems(repo, library, sdkExports) {
  const kind = libraryKind(repo, library)
  if (kind === 'npm') {
    if (!library.startsWith(`${npmSdk}/`) || !(`./${library.slice(npmSdk.length + 1)}` in sdkExports)) {
      return [`${library} is not an export of ${npmSdk} (packages/sdk/package.json), the published TypeScript SDK`]
    }
    return []
  }
  if (kind === 'rust') {
    if (repo.read(`${library}/src/lib.rs`) === undefined) return [`${library} is a Rust crate without a library (src/lib.rs)`]
    if (!/^\/\/!/mu.test(repo.read(`${library}/src/lib.rs`) ?? '')) {
      return [`${library}/src/lib.rs has no crate documentation (//!): a public library says what it offers`]
    }
    return []
  }
  if (kind !== 'go') return [`${library} is not a Go package, a Rust crate or an export of ${npmSdk}`]
  const problems = []
  const sources = (repo.list(library) ?? []).filter(name => name.endsWith(languages.go) && !name.endsWith('_test.go'))
  if (sources.some(name => goPackage(repo.read(`${library}/${name}`) ?? '') === 'main')) {
    problems.push(`${library} is a main package, a program rather than a library`)
  }
  if (library.split('/').includes('internal')) problems.push(`${library} is an internal package, which other modules can't import`)
  const module = goModule(repo, library)
  if (!module) problems.push(`${library} is in no Go module`)
  else if (module.path !== `${goModulePrefix}/${module.directory}`) {
    problems.push(
      `${library} is in module ${module.path}, which go get can't resolve: a public module in ${module.directory} is ${goModulePrefix}/${module.directory}`,
    )
  }
  const exported = sources.some(name => goDeclarations(repo.read(`${library}/${name}`) ?? '').some(found => /^[A-Z]/u.test(found)))
  if (!exported) problems.push(`${library} exports nothing`)
  return problems
}

/** Whether a Go import path is public API: the standard library, a declared library or a public Go SDK package. */
