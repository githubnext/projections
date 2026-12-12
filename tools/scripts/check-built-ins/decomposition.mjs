// The four checks of one decomposed built-in (see ../check-built-ins.mjs): a public library, an entry that uses only
// public API, an extension conformance test and an Extending section in its README.
import {goImports, goPackage, scriptImports} from './sources.mjs'
import {entryProblems} from './entry.mjs'
import {extendingHeading, goImportPath, libraryKind, libraryProblems, registryFile} from './library.mjs'

export * from './entry.mjs'
export * from './library.mjs'

export function conformanceProblems(repo, declaration) {
  const file = declaration.conformance
  const source = repo.read(file)
  if (source === undefined) return [`${file} doesn't exist: add a test that composes a convention of its own on top of the built-in`]
  const problems = []
  const test =
    (file.endsWith('_test.go') && /^func (?:Test|Example)\w*\(/mu.test(source)) ||
    /\.(?:test|spec)\.[cm]?[jt]sx?$/u.test(file) ||
    (file.endsWith('.rs') && /#\[test\]/u.test(source))
  if (!test) problems.push(`${file} is not a test`)
  if (!source.includes(declaration.composition)) {
    problems.push(`${file} never uses ${declaration.composition}, the built-in's default composition, to compose on top of it`)
  }
  const usesLibrary = declaration.library.some(library => {
    const kind = libraryKind(repo, library)
    // An external test package, as an extension is: one inside the library could use what it doesn't export.
    if (kind === 'go') return goPackage(source)?.endsWith('_test') && goImports(source).includes(goImportPath(repo, library) ?? '')
    // An integration test (a crate's tests/), compiled apart from the library, as an extension is.
    if (kind === 'rust') {
      const name = /^name\s*=\s*"([^"]+)"/mu.exec(repo.read(`${library}/Cargo.toml`) ?? '')?.[1] ?? ''
      const external = /(?:^|\/)tests\/[^/]+\.rs$/u.test(file) && !file.startsWith(`${library}/src/`)
      return external && new RegExp(`\\b${name.replaceAll('-', '_')}::`, 'u').test(source)
    }
    return scriptImports(source).includes(library)
  })
  if (!usesLibrary) {
    problems.push(
      `${file} doesn't use the built-in's library as an extension would: import it, from an external test package (package <name>_test) for Go or an integration test in tests/ for Rust`,
    )
  }
  return problems
}

/** (d): problems with the built-in's README. */
export function readmeProblems(repo, name) {
  const readme = `packages/${name}/README.md`
  const text = repo.read(readme)
  if (text === undefined) return [`${readme} doesn't exist`]
  return extendingHeading.test(text) ? [] : [`${readme} has no "## Extending" section: say how to compose a convention on top`]
}

const fields = ['library', 'entry', 'composition', 'conformance']

/** Every problem with one declared built-in. */
export function decompositionProblems(repo, name, declaration, context) {
  const missing = fields.filter(field => !declaration?.[field] || (Array.isArray(declaration[field]) && !declaration[field].length))
  if (missing.length) return [`${registryFile}: ${name} declares no ${missing.join(', ')}`]
  const normalized = {
    ...declaration,
    library: [declaration.library].flat(),
    entry: [declaration.entry].flat(),
    runtime: declaration.runtime ? [declaration.runtime].flat() : [],
  }
  return [
    ...normalized.library.flatMap(library => libraryProblems(repo, library, context.sdkExports)),
    ...entryProblems(repo, normalized, context, name),
    ...conformanceProblems(repo, normalized),
    ...readmeProblems(repo, name),
  ].map(problem => `${name}: ${problem}`)
}

/**
 * The ratchet and the declarations together. `registry` is .built-ins.yaml (`decomposed` and `pending`); `basePending`
 * the base revision's `pending`, or undefined before the list existed, when `existedInBase(name)` says whether the
 * built-in did; with neither (no base revision), additions go unchecked.
 */
