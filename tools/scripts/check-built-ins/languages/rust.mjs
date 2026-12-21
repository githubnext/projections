// The built-ins check's Rust adapter: a library is a crate, read from its manifest and source without a
// toolchain.
import {rustUses} from '../conformance-rust.mjs'
import {rustCrate, rustModules, rustPathDependencies, rustSource} from '../sources.mjs'
import {rustStages} from '../stages-rust.mjs'
import {languages, rustSdk} from '../names.mjs'

export const rust = {
  kind: 'rust',

  /** A directory with a Cargo manifest. */
  libraryKind: (repo, library) => repo.read(`${library}/Cargo.toml`) !== undefined,

  /** (a): a crate with a library that documents what it offers. */
  libraryProblems(repo, library) {
    if (repo.read(`${library}/src/lib.rs`) === undefined) return [`${library} is a Rust crate without a library (src/lib.rs)`]
    if (!/^\/\/!/mu.test(repo.read(`${library}/src/lib.rs`) ?? '')) {
      return [`${library}/src/lib.rs has no crate documentation (//!): a public library says what it offers`]
    }
    return []
  },

  ownsFile: file => file.endsWith(languages.rust),

  /** (b) for one Rust entry file: no modules of its own, and its crate depends only on its library, runtime and the SDK. */
  entryProblems(repo, file, source, declaration) {
    const problems = rustModules(source).map(
      name => `${file} declares module ${name}: the built-in's own code stays in its entry, the rest in its library`,
    )
    const crate = rustCrate(repo, file)
    if (!crate) return [...problems, `${file} is in no Rust crate`]
    const allowed = new Set([rustSdk, ...declaration.library, ...(declaration.runtime ?? [])])
    for (const dependency of rustPathDependencies(crate.directory, crate.manifest, repo.read('Cargo.toml') ?? '')) {
      if (!allowed.has(dependency)) {
        problems.push(`${crate.directory}/Cargo.toml depends on ${dependency}, which is neither its library, its runtime nor the Rust SDK`)
      }
    }
    return problems
  },

  /** (c): a test case uses the composition through the library's crate. */
  conformanceEvidence: (repo, file, source, libraries, composition) => rustUses(repo, source, libraries, composition),

  /** An integration test (a crate's tests/), compiled apart from the library, as an extension is. */
  testsThroughLibrary(repo, file, source, library) {
    const name = /^name\s*=\s*"([^"]+)"/mu.exec(repo.read(`${library}/Cargo.toml`) ?? '')?.[1] ?? ''
    const external = /(?:^|\/)tests\/[^/]+\.rs$/u.test(file) && !file.startsWith(`${library}/src/`)
    // Named by path (`crate::`) or a `use` (`use crate as alias;`), in code rather than a comment.
    return external && new RegExp(`\\b${name.replaceAll('-', '_')}\\b`, 'u').test(rustSource(source))
  },

  /** (e) and (f): the crate's stage names, the factories that build them and its reads of the inputs. */
  stages: rustStages,
}
