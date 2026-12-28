// The built-ins check's Ruby adapter: a library is a module of a gem under the Ruby extractors' directory
// (`packages/extractors/sdk-ruby`), a directory with its `.rb` file beside it in the gem's `lib/`, read from its source
// and gemspec without an interpreter. Interim, as the bridge that runs a Ruby built-in is
// (.decisions/0102-built-ins-bundled-until-their-package-publishes.md), but for where its libraries live.
import {escape, reachable} from '../bodies.mjs'
import {languages, rubyExtractors, rubySdkRequire} from '../names.mjs'
import {parent} from '../paths.mjs'
import {rubyCode, rubyGem, rubyMethods, rubyModule, rubyRequirePath, rubyRequires, rubyShadows, rubySources} from '../ruby.mjs'
import {lineAt, optionsModule} from '../stages-text.mjs'

/** A Ruby stage name: a constant `STAGE_<NAME> = …`. */
const stageConstant = /^[ \t]*(STAGE_[A-Z0-9_]+)\s*=(?![=~])/gmu
/** Reads of the inputs: a request's `inputs`, or the definition's `["inputs"]`, `.fetch("inputs"` or `.dig("inputs"`. */
const inputReads = /\.\s*inputs\b|\[\s*["']inputs["']\s*\]|\.\s*(?:fetch|dig)\s*\(\s*["']inputs["']/gu

/** The SDK's and the libraries' `lib/` directories, where an entry's requires resolve. */
const loadPath = (repo, libraries) => [
  `${rubyExtractors}/lib`,
  ...libraries
    .map(library => rubyGem(repo, library))
    .filter(Boolean)
    .map(gem => `${gem.root}/lib`),
]

/** Whether a require of `path` is of the SDK or one of the libraries' gems: a file on their load path. */
const publicRequire = (repo, path, libraries) =>
  (path === rubySdkRequire || path.startsWith(`${rubySdkRequire}/`)) &&
  loadPath(repo, libraries).some(directory => repo.read(`${directory}/${path}.rb`) !== undefined)

/** The qualified module of each library: `[{library, name}]`, for those that declare theirs. */
const modulesOf = (repo, libraries) =>
  libraries
    .map(library => ({library, name: rubyModule(rubyCode(repo.read(`${library}.rb`) ?? ''), library.split('/').at(-1))?.name}))
    .filter(({name}) => name)

/**
 * The constants `code` aliases to one of `modules` (`Schema = Projections::Rails::Schema`, with `Projections` itself an
 * alias of `GitHubNext::Projections`), each qualified name included.
 */
function aliases(code, modules) {
  const assigned = new Map()
  for (const [, name, value] of code.matchAll(/^[ \t]*([A-Z]\w*)\s*=\s*((?:::)?[A-Z]\w*(?:::[A-Z]\w*)*)[ \t]*$/gmu)) {
    assigned.set(name, value.replace(/^::/u, ''))
  }
  const expand = value => {
    let expanded = value
    for (let depth = 0; depth < assigned.size; depth++) {
      const [head, ...rest] = expanded.split('::')
      if (!assigned.has(head)) break
      expanded = [assigned.get(head), ...rest].join('::')
    }
    return expanded
  }
  const names = new Set(modules)
  for (const [name, value] of assigned) if (modules.includes(expand(value))) names.add(name)
  return [...names]
}

export const ruby = {
  kind: 'ruby',

  /** A library directory: one with its `.rb` file beside it, as a gem's `lib/` lays a module out. */
  libraryKind: (repo, library) => repo.read(`${library}.rb`) !== undefined,

  /** (a): a documented module its gem ships, under the Ruby extractors' directory, defining something. */
  libraryProblems(repo, library) {
    const problems = []
    if (!library.startsWith(`${rubyExtractors}/`)) {
      problems.push(`${library} isn't in ${rubyExtractors}, whose gems publish the Ruby built-ins' libraries`)
    }
    const gem = rubyGem(repo, library)
    if (!gem || !rubyRequirePath(repo, library)) return [...problems, `${library} is in no gem's lib/ (a *.gemspec above it)`]
    if (!/["']lib\/\*\*\/\*\.rb["']/u.test(gem.text)) problems.push(`${gem.path} doesn't ship lib/**/*.rb: list it in its files`)
    if (repo.read(`${gem.root}/README.md`) === undefined) {
      problems.push(`${gem.root} has no README.md: a public library says what it offers`)
    }
    const source = repo.read(`${library}.rb`) ?? ''
    const code = rubyCode(source)
    const declared = rubyModule(code, library.split('/').at(-1))
    if (!declared) return [...problems, `${library}.rb declares no module of its name: a library is a module`]
    // Its documentation: the comment lines directly above its `module` line.
    const above = source.slice(0, declared.index).split('\n').slice(0, -1)
    if (!/^\s*#/u.test(above.at(-1) ?? '')) {
      problems.push(`${library}.rb has no comment documenting its module: a public library says what it offers`)
    }
    // Its name is a symbol, which code blanks: the call is code, its argument the source's.
    const hidden = new RegExp(`\\bprivate_constant\\b[^\\n]*:${escape(declared.name.split('::').at(-1))}\\b`, 'gu')
    if ([...source.matchAll(hidden)].some(match => code.startsWith('private_constant', match.index))) {
      problems.push(`${library}.rb makes ${declared.name} a private constant: a built-in's library is public API`)
    }
    if (!/^[ \t]*def[ \t]+(?:self\.)?[a-z]/mu.test(code) && !/^[ \t]*[A-Z][A-Z0-9_]*\s*=(?![=~])/mu.test(code)) {
      problems.push(`${library} exports nothing: its module defines no method and no constant`)
    }
    return problems
  },

  ownsFile: file => file.endsWith(languages.ruby),

  /**
   * (b) for one Ruby entry file: it requires only the SDK and its libraries (files of their gems), nothing relative, and
   * nothing else in its directory is private code of its.
   */
  entryProblems(repo, file, source, declaration, context, libraries) {
    const problems = []
    for (const {kind, path} of rubyRequires(source)) {
      if (kind !== 'require') problems.push(`${file} loads ${path} with ${kind}: private code of the entry`)
      else if (!publicRequire(repo, path, libraries)) problems.push(`${file} requires ${path}, which is neither its library nor public API`)
    }
    const directory = parent(file)
    for (const name of repo.list(directory) ?? []) {
      const sibling = `${directory}/${name}`
      if (name.endsWith(languages.ruby) && !declaration.entry.includes(sibling)) {
        problems.push(`${sibling} is beside the entry ${file} but isn't its entry: private code of the entry`)
      }
    }
    return problems
  },

  /**
   * (c): a test case (a `test_…` method of a `Minitest::Test` class), or a method of the file one calls, uses the
   * composition through the library's module: `Schema.defaults`, by its qualified name or a constant aliasing it.
   */
  conformanceEvidence(repo, file, source, libraries, composition) {
    const named = /(?:^|\/)(?:test_\w+|\w+_test)\.rb$/u.test(file)
    const code = rubyCode(source)
    const methods = rubyMethods(code)
    const tested = named && /\bclass[ \t]+\w+[ \t]*<[ \t]*(?:::)?(?:Minitest::)?Test\b/u.test(code)
    const tests = tested ? methods.filter(({name, singleton}) => !singleton && name.startsWith('test_')) : []
    const member = composition.replace(/\(\)$/u, '').split('.').at(-1)
    const names = aliases(
      code,
      modulesOf(repo, libraries).map(({name}) => name),
    )
    const uses = body =>
      names.some(name => new RegExp(`(?<![\\w:])(?:::)?${escape(name)}\\s*\\.\\s*${escape(member)}(?!\\w)`, 'u').test(body))
    // A method a test calls through `self` or its class runs too: reachability reads those calls as bare ones.
    const calls = methods.map(original => ({
      ...original,
      body: original.body.replaceAll(/\b(?:self|[A-Z]\w*)\.(?=[a-z_])/gu, match => ' '.repeat(match.length)),
      original,
    }))
    const roots = calls.filter(({original}) => tests.includes(original))
    const live = reachable(calls, roots, rubyShadows).map(({original}) => original)
    return {test: tests.length > 0, uses: live.some(({body}) => uses(body))}
  },

  /** A test outside the library's directory that requires it, or a file of its gem that does, as an extension does. */
  testsThroughLibrary(repo, file, source, library) {
    const path = rubyRequirePath(repo, library)
    const gem = rubyGem(repo, library)
    if (!path || file.startsWith(`${library}/`) || file === `${library}.rb`) return false
    return rubyRequires(source).some(
      ({kind, path: required}) =>
        kind === 'require' &&
        (required === path || (path.startsWith(`${required}/`) && repo.read(`${gem.root}/lib/${required}.rb`) !== undefined)),
    )
  },

  /** (e) and (f): the library's stage names, the factories that build them and its reads of the inputs. */
  stages(repo, library) {
    const names = []
    const built = new Set()
    const reads = []
    for (const file of rubySources(repo, library)) {
      const source = repo.read(file) ?? ''
      const code = rubyCode(source)
      names.push(...[...code.matchAll(stageConstant)].map(([, constant]) => constant))
      const methods = rubyMethods(code)
      // A factory: a public method that makes a stage, `Stage.new(STAGE_…)`.
      for (const {name, body} of methods) {
        if (name.startsWith('_') || !/\bStage\s*\.\s*new\b/u.test(body)) continue
        for (const [used] of body.matchAll(/\bSTAGE_[A-Z0-9_]+/gu)) built.add(used)
      }
      if (optionsModule(file.slice(library.length + 1), 'rb')) continue
      // The library's entry declaration, which runs a composition as an extractor, may read them: `def run`.
      const entries = methods.filter(({name}) => name === 'run')
      for (const read of source.matchAll(inputReads)) {
        const inEntry = entries.some(({index, text}) => read.index >= index && read.index < index + text.length)
        if (code[read.index] !== source[read.index] || inEntry) continue
        reads.push({file, line: lineAt(source, read.index), text: read[0].trim()})
      }
    }
    return {names, built, reads}
  },
}
