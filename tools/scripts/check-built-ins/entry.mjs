// The second check: a built-in's entry, its own code, uses only public API.
import {
  codeLines,
  goDeclarations,
  goImports,
  goRefers,
  goStandard,
  normalize,
  parent,
  rustCrate,
  rustModules,
  rustPathDependencies,
  scriptImports,
} from './sources.mjs'
import {
  entryLineCeiling,
  firstPartyScope,
  goImportPath,
  goSdkModule,
  languages,
  libraryKind,
  npmSdk,
  rustSdk,
  scriptFile,
} from './library.mjs'

function goPublic(path, libraries) {
  if (goStandard(path) || libraries.includes(path)) return true
  if (path !== goSdkModule && !path.startsWith(`${goSdkModule}/`)) return false
  const within = path.slice(goSdkModule.length + 1).split('/')
  return !within.includes('internal') && within[0] !== 'cmd'
}

/** (b) for one Go entry file. */
function goEntryProblems(repo, file, source, declaration, goLibraries) {
  const problems = goImports(source)
    .filter(path => !goPublic(path, goLibraries))
    .map(path => `${file} imports ${path}, which is neither its library nor public API`)
  const directory = parent(file)
  for (const name of repo.list(directory) ?? []) {
    const sibling = `${directory}/${name}`
    if (!name.endsWith(languages.go) || name.endsWith('_test.go') || declaration.entry.includes(sibling)) continue
    for (const declared of goDeclarations(repo.read(sibling) ?? '')) {
      if (goRefers(source, declared)) {
        problems.push(`${file} uses ${declared}, declared beside it in ${sibling}: private code of the entry's package`)
      }
    }
  }
  return problems
}

/** (b) for one Rust entry file. */
function rustEntryProblems(repo, file, source, declaration) {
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
}

/** (b) for one TypeScript or JavaScript entry file: relative imports stay in the entry, first-party ones are public. */
function scriptEntryProblems(file, source, declaration, sdkBundled) {
  const problems = []
  for (const specifier of scriptImports(source)) {
    if (specifier.startsWith('.')) {
      const target = normalize(`${parent(file)}/${specifier}`)
      const inside = [...declaration.entry, ...declaration.library].some(
        path => path === target || path.replace(/\.[^./]+$/u, '') === target.replace(/\.[^./]+$/u, ''),
      )
      if (!inside) problems.push(`${file} imports ${specifier}, private code beside the entry rather than its library`)
    } else if (specifier.startsWith(firstPartyScope) || specifier === npmSdk) {
      // The whole specifier: a workspace the SDK bundles publishes only the entries the SDK re-exports.
      if (!sdkBundled.has(specifier)) problems.push(`${file} imports ${specifier}, which ${npmSdk} doesn't publish`)
    }
  }
  return problems
}

/** (b): problems with the built-in's entry, its own code. */
export function entryProblems(repo, declaration, context, name) {
  const problems = []
  // The built-in's own entry point is always one: the catalog crate's lib.rs, or the renderer's main module.
  const own = name?.startsWith('extractors/')
    ? [`packages/${name}/src/lib.rs`]
    : [`packages/${name}/src/main.ts`, `packages/${name}/src/main.tsx`]
  if (name && !own.some(file => declaration.entry.includes(file))) {
    problems.push(`its entry must include ${own.join(' or ')}, the code the catalog or the Inspector runs`)
  }
  const goLibraries = declaration.library
    .filter(library => libraryKind(repo, library) === 'go')
    .map(library => goImportPath(repo, library))
    .filter(Boolean)
  for (const file of declaration.entry) {
    const source = repo.read(file)
    if (source === undefined) {
      problems.push(`${file} doesn't exist`)
      continue
    }
    const lines = codeLines(file, source)
    if (lines > entryLineCeiling) {
      problems.push(
        `${file} has ${lines} lines of code, more than the ${entryLineCeiling} a composition needs: move the rest to its library`,
      )
    }
    if (file.endsWith(languages.go)) problems.push(...goEntryProblems(repo, file, source, declaration, goLibraries))
    else if (file.endsWith(languages.rust)) problems.push(...rustEntryProblems(repo, file, source, declaration))
    else if (scriptFile.test(file)) problems.push(...scriptEntryProblems(file, source, declaration, context.sdkBundled))
    else problems.push(`${file}: the check reads Go, Rust, TypeScript and JavaScript entries; teach it this language first`)
  }
  return problems
}

/** (c): problems with the conformance test, which composes a convention on top of the default composition. */
