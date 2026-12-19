// The built-ins check's C# adapter: a library is a project of the .NET SDK, read from its project file and source
// without the .NET SDK. MSBuild can add references the project file doesn't show (Directory.Build.props, targets,
// imports), so the .NET job also checks the references MSBuild evaluates for each entry project.
import {reachable} from '../bodies.mjs'
import {
  csharpCode,
  csharpMethods,
  csharpNamespace,
  csharpShadows,
  csharpUsings,
  isTest,
  memberUse,
  projectIn,
  projectItems,
  projectOf,
  projectProperty,
  rootNamespace,
  within,
} from '../csharp.mjs'
import {dotnetSdk, dotnetSdkNamespace, languages} from '../names.mjs'
import {normalize, parent} from '../paths.mjs'

/** The .cs files of a project's directory, its subdirectories aside. */
const sourcesOf = (repo, directory) => (repo.list(directory) ?? []).filter(name => name.endsWith(languages.csharp))

/** Whether a namespace is public API to an entry: the BCL's, the SDK's, or one of its libraries'. */
const publicNamespace = (name, libraries) =>
  name === 'System' || within(name, 'System') || within(name, dotnetSdkNamespace) || libraries.some(space => within(name, space))

/** A public type declared in `code`. */
const publicType =
  /\bpublic\s+(?:(?:static|sealed|abstract|partial|readonly|ref|unsafe)\s+)*(?:class|struct|interface|enum|record|delegate)\b/u

export const csharp = {
  kind: 'csharp',

  /** A directory with a C# project file. */
  libraryKind: (repo, library) => Boolean(projectIn(repo, library)),

  /** (a): a packable library of the .NET SDK, documented, exporting something, giving nothing friend access. */
  libraryProblems(repo, library) {
    const project = projectIn(repo, library)
    const problems = []
    if (!library.startsWith(`${dotnetSdk}/`)) {
      problems.push(`${library} isn't in the .NET SDK (${dotnetSdk}), which publishes the built-ins' libraries`)
    }
    if (projectProperty(project.text, 'OutputType')?.toLowerCase() === 'exe') {
      problems.push(`${project.path} is a program (OutputType Exe), rather than a library`)
    }
    if (projectProperty(project.text, 'IsPackable')?.toLowerCase() === 'false') {
      problems.push(`${project.path} isn't packable, so the SDK doesn't publish it`)
    }
    if (repo.read(`${library}/README.md`) === undefined) problems.push(`${library} has no README.md: a public library says what it offers`)
    const sources = sourcesOf(repo, library).map(name => csharpCode(repo.read(`${library}/${name}`) ?? ''))
    if (!sources.some(code => publicType.test(code))) problems.push(`${library} exports nothing: it declares no public type`)
    if (/\bInternalsVisibleTo\b/u.test(project.text) || sources.some(code => /\bInternalsVisibleTo\b/u.test(code))) {
      problems.push(`${library} gives another assembly its internals (InternalsVisibleTo): a built-in uses only public API`)
    }
    return problems
  },

  ownsFile: file => file.endsWith(languages.csharp),

  /**
   * (b) for one C# entry file: its `using`s name only public API (the BCL, the SDK, its libraries), its project
   * references only its libraries and the SDK and no package, and nothing else in its project is private code of its.
   */
  entryProblems(repo, file, source, declaration, context, libraries) {
    const spaces = libraries.map(library => rootNamespace(repo, library)).filter(Boolean)
    const problems = csharpUsings(csharpCode(source))
      .filter(name => !publicNamespace(name, spaces))
      .map(name => `${file} uses ${name}, which is neither its library nor public API`)
    const project = projectOf(repo, file)
    if (!project) return [...problems, `${file} is in no C# project`]
    const directory = parent(project.path)
    const allowed = new Set(libraries)
    for (const reference of projectItems(project.text, 'ProjectReference')) {
      const target = parent(normalize(`${directory}/${reference}`))
      if (!allowed.has(target) && target !== `${dotnetSdk}/${dotnetSdkNamespace}`) {
        problems.push(`${project.path} references ${target}, which is neither its library nor the SDK`)
      }
    }
    for (const reference of projectItems(project.text, 'PackageReference')) {
      problems.push(`${project.path} references the package ${reference}: an entry composes its library, and the library holds the rest`)
    }
    for (const name of sourcesOf(repo, directory)) {
      if (!declaration.entry.includes(`${directory}/${name}`)) {
        problems.push(`${directory}/${name} is in the entry's project but not its entry: private code of the entry`)
      }
    }
    return problems
  },

  /** (c): a test case, or a method of the file one calls, uses the composition (`Type.Member`) through the library. */
  conformanceEvidence(repo, file, source, libraries, composition) {
    const code = csharpCode(source)
    const methods = csharpMethods(code)
    const tests = methods.filter(method => isTest(method.attributes))
    const live = reachable(methods, tests, csharpShadows)
    const [type, member] = composition.replace(/\(\)$/u, '').split('.').slice(-2)
    const usings = csharpUsings(code)
    const uses = libraries.some(library => {
      const space = rootNamespace(repo, library)
      if (!space || !member) return false
      const imported = usings.includes(space) || within(csharpNamespace(code) ?? '', space)
      const pattern = memberUse(type, member, space)
      return live.some(({body}) => {
        const found = pattern.exec(body)
        return found && (imported || found[0].replaceAll(/\s/gu, '').startsWith(`${space}.`))
      })
    })
    return {test: tests.length > 0, uses}
  },

  /** A test in a project of its own that references the library, outside its namespace, as an extension is. */
  testsThroughLibrary(repo, file, source, library) {
    const project = projectOf(repo, file)
    const space = rootNamespace(repo, library)
    if (!project || !space || file.startsWith(`${library}/`)) return false
    const references = projectItems(project.text, 'ProjectReference').map(reference =>
      parent(normalize(`${parent(project.path)}/${reference}`)),
    )
    const code = csharpCode(source)
    return references.includes(library) && !within(csharpNamespace(code) ?? '', space) && csharpUsings(code).includes(space)
  },
}
