// The built-ins check's Go adapter: a library is a Go package, read from source without a toolchain.
import {goUses} from '../conformance-go.mjs'
import {goDeclarations, goImportPath, goImports, goModule, goPackage, goRefers, goStandard, parent} from '../sources.mjs'
import {goModulePrefix, goSdkModule, languages} from '../names.mjs'
import {goStages} from '../stages-native.mjs'

const sourcesOf = (repo, library) => (repo.list(library) ?? []).filter(name => name.endsWith(languages.go) && !name.endsWith('_test.go'))

/** Whether a Go import path is public API: the standard library, a declared library or a public Go SDK package. */
function goPublic(path, libraries) {
  if (goStandard(path) || libraries.includes(path)) return true
  if (path !== goSdkModule && !path.startsWith(`${goSdkModule}/`)) return false
  const within = path.slice(goSdkModule.length + 1).split('/')
  return !within.includes('internal') && within[0] !== 'cmd'
}

export const go = {
  kind: 'go',

  /** A directory with Go sources other than tests. */
  libraryKind: (repo, library) => sourcesOf(repo, library).length > 0,

  /** (a): a package other modules can import (not main, not internal, in a module go get resolves) that exports something. */
  libraryProblems(repo, library) {
    const problems = []
    const sources = sourcesOf(repo, library)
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
  },

  ownsFile: file => file.endsWith(languages.go),

  /** (b) for one Go entry file: it imports only public API, and uses nothing private declared beside it. */
  entryProblems(repo, file, source, declaration, context, libraries) {
    const importPaths = libraries.map(library => goImportPath(repo, library)).filter(Boolean)
    const problems = goImports(source)
      .filter(path => !goPublic(path, importPaths))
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
  },

  /** (c): go test runs only the tests in _test.go files. */
  conformanceEvidence: (repo, file, source, libraries, composition) =>
    file.endsWith('_test.go') ? goUses(repo, source, libraries, composition) : {test: false, uses: false},

  /** An external test package, as an extension is: one inside the library could use what it doesn't export. */
  testsThroughLibrary: (repo, file, source, library) =>
    goPackage(source)?.endsWith('_test') && goImports(source).includes(goImportPath(repo, library) ?? ''),

  /** (e) and (f): the package's stage names, the factories that build them and its reads of the inputs. */
  stages: goStages,
}
