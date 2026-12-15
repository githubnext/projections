// Code breakdown, part of extract.mjs: how far each product file is verified beyond its example tests, read from the
// project's own configuration. Proved comes only from Verus (`verus!` blocks in a crate with a `verus.toml`); the
// rest is evidence, which the extraction keeps apart from proof.
import {MUTANTS_CONFIGS, VERUS_CONFIG} from './constants.mjs'
import {globPattern} from './classify.mjs'

/** The string array a TOML key holds (`examine_globs = ["…", …]`), its comments left out; `[]` without one. */
export function tomlStrings(text, key) {
  const match = new RegExp(`^${key}\\s*=\\s*\\[([^\\]]*)\\]`, 'mu').exec(text ?? '')
  if (!match) return []
  const body = match[1]
    .split('\n')
    .map(line => line.replace(/^\s*#.*$/u, ''))
    .join('\n')
  return [...body.matchAll(/"((?:\\.|[^"\\])*)"|'([^']*)'/gu)].map(found => found[1] ?? found[2])
}

/** The product files cargo-mutants examines: each configuration's `examine_globs` less its `exclude_globs`. */
export function mutationChecked(read) {
  const configurations = MUTANTS_CONFIGS.map(file => ({file, text: read(file)})).filter(entry => entry.text)
  const matchers = configurations.map(({file, text}) => ({
    file,
    examine: tomlStrings(text, 'examine_globs').map(globPattern),
    exclude: tomlStrings(text, 'exclude_globs').map(globPattern),
  }))
  return {
    configurations: configurations.map(entry => entry.file),
    has: file => matchers.some(({examine, exclude}) => examine.some(glob => glob.test(file)) && !exclude.some(glob => glob.test(file))),
  }
}

/** The crates Verus checks: each directory holding a `verus.toml`. */
export function verusCrates(files) {
  const crates = files
    .filter(file => file === VERUS_CONFIG || file.endsWith(`/${VERUS_CONFIG}`))
    .map(file => file.slice(0, -VERUS_CONFIG.length))
  return {crates: crates.map(prefix => prefix.replace(/\/$/u, '') || '.'), has: file => crates.some(prefix => file.startsWith(prefix))}
}

const PROPTEST = /\bproptest!|\buse\s+proptest\b|\bproptest::/u

/**
 * Where proptest runs: `files` (product Rust files a property test exercises module by module: one using proptest in
 * its own test module, or the files of a module whose `tests.rs` or `tests/` in `src/` does) and `suites` (property
 * test files of a crate's `tests/` directory, which test the crate through its API, so no one file is attributed).
 * `rust` are the project's Rust files, `read` reads one and `isTest(file)` says whether a file is a test.
 */
export function propertyTested(rust, read, isTest) {
  const users = rust.filter(file => PROPTEST.test(read(file)))
  const files = new Set()
  const suites = []
  for (const file of users) {
    if (!isTest(file)) {
      files.add(file)
      continue
    }
    const source = file.indexOf('/src/')
    if (source === -1) {
      suites.push(file)
      continue
    }
    // `src/a/b/tests.rs` or `src/a/b/tests/x.rs` tests module `src/a/b`: `b.rs`, `b/mod.rs` and the files in `b/`.
    const name = file.slice(file.lastIndexOf('/') + 1)
    const module = /^tests?\.rs$/u.test(name) ? file.slice(0, file.lastIndexOf('/')) : file.slice(0, file.lastIndexOf('/tests/'))
    for (const candidate of rust) {
      const inModule = candidate.startsWith(`${module}/`) && !candidate.slice(module.length + 1).includes('/')
      if ((candidate === `${module}.rs` || inModule) && !isTest(candidate)) files.add(candidate)
    }
  }
  return {files, suites: suites.toSorted()}
}
