// The built-ins check's Swift adapter: a library is a library target of a SwiftPM package (`<package>/Sources/<Module>`,
// a `.library` product of its `Package.swift`), read from source without a toolchain. An entry is a built-in's program,
// `main.swift` composing its library, in an executable target of its own. A conformance test is a Swift Testing test
// (`@Test`, neither disabled nor in a disabled `@Suite`) that imports the library as an extension does, without `@testable`.
import {escape, functionAt, reachable} from '../bodies.mjs'
import {languages, swiftSdkModules} from '../names.mjs'
import {lineAt} from '../stages-text.mjs'
import {swiftCode, swiftFunctions, swiftImports, swiftProgram, swiftShadows, swiftTestCases, swiftTypes} from '../swift-code.mjs'

/** The modules any Swift entry may import besides its libraries and the SDK: Foundation's. */
const foundation = /^Foundation(?:Essentials|Networking|XML)?$/u

/** The package directory and module of a target directory (`<package>/Sources/<Module>`), or undefined. */
function targetOf(path) {
  const match = /^(.+)\/Sources\/([^/]+)(?:\/|$)/u.exec(path)
  return match ? {package: match[1], module: match[2]} : undefined
}

/** The `.swift` files under `directory`, recursively. */
function swiftSources(repo, directory) {
  const files = (repo.list(directory) ?? []).filter(name => name.endsWith(languages.swift)).map(name => `${directory}/${name}`)
  return [...files, ...(repo.directories?.(directory) ?? []).flatMap(name => swiftSources(repo, `${directory}/${name}`))]
}

/** A Swift stage name: a `public static let stage<Name> = "…"`. */
const stageConstant = /\bpublic\s+static\s+let\s+(stage[A-Z]\w*)\s*(?::\s*String\s*)?=/gu
/** A public static function returning a `Stage<…>`: its body names the stages it builds. */
const stageFactory = /\bpublic\s+static\s+func\s+(\w+)\s*(?:<[^>{}]*>\s*)?\(/gu
/** Reads of the inputs: a request's `inputs`, or the definition's `["inputs"]`. */
const inputReads = /\.\s*inputs\b|\[\s*"inputs"\s*\]/gu

/** Whether `code` uses `composition` (`Type.member`) through one of `modules`, in code a test case of it runs. */
function usesComposition(code, modules, composition) {
  const [type, member] = composition.replace(/\(\)$/u, '').split('.').slice(-2)
  if (!member) return false
  const imported = swiftImports(code).some(({module}) => modules.includes(module))
  const names = [...(imported && !swiftTypes(code).includes(type) ? [type] : []), ...modules.map(module => `${module}.${type}`)]
  // A call through `Self.`, `self.` or a type the file declares reads as a bare one, so reachability follows it; one
  // through another type, such as the library's (`Shop.items()`), never reaches a function of the file by its name.
  const qualifier = new RegExp(String.raw`\b(?:${['self', 'Self', ...swiftTypes(code)].map(escape).join('|')})\.(?=[a-z_])`, 'gu')
  const functions = swiftFunctions(code).map(original => ({
    ...original,
    body: original.body.replaceAll(qualifier, match => ' '.repeat(match.length)),
    original,
  }))
  const roots = functions.filter(({original}) => swiftTestCases([original]).length)
  const live = reachable(functions, roots, swiftShadows).map(({original}) => original)
  const call = name => new RegExp(`(?<![\\w.])${escape(name)}\\s*\\.\\s*${escape(member)}\\b`, 'u')
  return live.some(({body, text}) => names.some(name => !swiftShadows(text, name.split('.')[0]) && call(name).test(body)))
}

/** The modules of `libraries`: their targets' names. */
const modulesOf = libraries => libraries.map(library => targetOf(library)?.module).filter(Boolean)

export const swift = {
  kind: 'swift',

  /** A target directory of a SwiftPM package, holding Swift sources. */
  libraryKind: (repo, library) => {
    const target = targetOf(library)
    return Boolean(target) && repo.read(`${target.package}/Package.swift`) !== undefined && swiftSources(repo, library).length > 0
  },

  /** (a): a library product of its package, documented, exporting a public declaration, and not a program. */
  libraryProblems(repo, library) {
    const {package: root, module} = targetOf(library)
    const problems = []
    // Its product names are literals, so the manifest is read with its comments alone left out.
    const manifest = (repo.read(`${root}/Package.swift`) ?? '').replaceAll(/\/\/[^\n]*|\/\*[\s\S]*?\*\//gu, ' ')
    const products = [...manifest.matchAll(/\.library\s*\(([^)]*)\)/gu)].map(([, body]) => body)
    if (!products.some(body => new RegExp(`targets\\s*:\\s*\\[[^\\]]*"${escape(module)}"`, 'u').test(body))) {
      problems.push(`${root}/Package.swift has no library product of ${module}: a team depends on a product`)
    }
    if (repo.read(`${root}/README.md`) === undefined) problems.push(`${root} has no README.md: a public library says what it offers`)
    const sources = swiftSources(repo, library).map(file => ({file, code: swiftCode(repo.read(file) ?? '')}))
    if (
      !sources.some(({code}) =>
        /\b(?:public|open)\s+(?:(?:static|final)\s+)*(?:struct|class|enum|protocol|func|let|var|typealias|actor)\b/u.test(code),
      )
    ) {
      problems.push(`${library} exports nothing: it declares nothing public`)
    }
    for (const {file: program} of sources.filter(({file, code}) => swiftProgram(file, code))) {
      problems.push(`${program} is a program's entry: a library has none`)
    }
    return problems
  },

  ownsFile: file => file.endsWith(languages.swift),

  /**
   * (b) for one Swift entry file: it imports only Foundation, the SDK and its libraries, it's in a target of its own,
   * not its library's (inside one, it could use the library's internal code), and that target holds nothing but its
   * entries, so it has no private code.
   */
  entryProblems(repo, file, source, declaration, context, libraries) {
    const modules = modulesOf(libraries)
    const code = swiftCode(source)
    const problems = swiftImports(code)
      .filter(
        ({module, testable}) => testable || !(foundation.test(module) || swiftSdkModules.includes(module) || modules.includes(module)),
      )
      .map(({module, testable}) => `${file} imports ${testable ? '@testable ' : ''}${module}, which is neither its library nor public API`)
    const target = targetOf(file)
    if (!target) return [...problems, `${file} isn't in a target's Sources directory`]
    if (modules.includes(target.module)) {
      problems.push(
        `${file} is in its library's target ${target.module}, where it can use the library's internal code: move it to a target of its own`,
      )
    }
    for (const other of swiftSources(repo, `${target.package}/Sources/${target.module}`)) {
      if (!declaration.entry.includes(other)) {
        problems.push(`${other} is compiled into the entry's target but isn't its entry: private code of the entry`)
      }
    }
    return problems
  },

  /** (c): a test case (`@Test`), or a function of the file one calls, uses the composition through the library. */
  conformanceEvidence(repo, file, source, libraries, composition) {
    const code = swiftCode(source)
    const test = file.includes('/Tests/') && swiftTestCases(swiftFunctions(code)).length > 0
    return {test, uses: usesComposition(code, modulesOf(libraries), composition)}
  },

  /** A test that imports the library as an extension does, without `@testable`, and uses the composition through it. */
  testsThroughLibrary(repo, file, source, library, composition) {
    const module = targetOf(library)?.module
    const code = swiftCode(source)
    const imports = swiftImports(code).filter(imported => imported.module === module)
    return imports.length > 0 && imports.every(({testable}) => !testable) && usesComposition(code, [module], composition)
  },

  /** (e) and (f): the library's stage names, the factories that build them and its reads of the inputs. */
  stages(repo, library) {
    const names = []
    const built = new Set()
    const reads = []
    for (const file of swiftSources(repo, library)) {
      const source = repo.read(file) ?? ''
      const code = swiftCode(source)
      names.push(...[...code.matchAll(stageConstant)].map(([, constant]) => constant))
      const functions = swiftFunctions(code)
      for (const found of code.matchAll(stageFactory)) {
        const {body, text} = functionAt(code, found, found[1], found.index + found[0].length)
        if (!/->\s*(?:[\w.]+\.)?Stage\s*</u.test(text.slice(0, text.length - body.length))) continue
        for (const [used] of body.matchAll(/\bstage[A-Z]\w*/gu)) built.add(used)
      }
      if (/Options\.swift$/u.test(file)) continue
      // The library's entry declaration, which runs a composition as an extractor, may read them: `func run`.
      const entries = functions.filter(({name}) => name === 'run').map(({text}) => [code.indexOf(text), code.indexOf(text) + text.length])
      // Read in the source, since a literal's text is blanked in the code: one whose first character the code blanked
      // is in a comment or a literal.
      for (const read of source.matchAll(inputReads)) {
        if (code[read.index] !== source[read.index]) continue
        if (entries.some(([start, end]) => read.index >= start && read.index < end)) continue
        reads.push({file, line: lineAt(code, read.index), text: read[0].replaceAll(/\s/gu, '')})
      }
    }
    return {names, built, reads}
  },
}
