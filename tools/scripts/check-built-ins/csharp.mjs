// Readers of C# source and MSBuild project files for the built-ins check (../check-built-ins.mjs), from text, without
// the .NET SDK: code with its comments and literals removed, `using` directives, namespaces, methods and test cases,
// and a project's references. MSBuild can add references through Directory.Build.props, targets and imports, so a
// project file alone isn't the reference set: the .NET job checks the references MSBuild evaluates too.
import {bare, closing, escape} from './bodies.mjs'
import {normalize, parent} from './paths.mjs'

/** Each alias `code`'s `using` directives declare (`using Library = A.B;`), by its name: what it stands for. */
export const csharpAliases = code =>
  new Map([...code.matchAll(/^\s*(?:global\s+)?using\s+(\w+)\s*=\s*([\w.]+)\s*;/gmu)].map(([, alias, target]) => [alias, target]))

/** The namespaces `code`'s `using` directives import, a `using static`'s type included, aliases' targets too. */
export const csharpUsings = code =>
  [...code.matchAll(/^\s*(?:global\s+)?using\s+(?:static\s+)?(?:\w+\s*=\s*)?([\w.]+)\s*;/gmu)].map(([, name]) => name)

/** The namespace a C# file declares (file-scoped or block), if any. */
export const csharpNamespace = code => /^\s*namespace\s+([\w.]+)/mu.exec(code)?.[1]

/** Whether `name` is `space` or a namespace inside it. */
export const within = (name, space) => name === space || name.startsWith(`${space}.`)

/** An MSBuild project file without its comments, read to the end: an unclosed one runs to the end of the file. */
export function withoutXmlComments(project) {
  let out = ''
  for (let at = 0; at < project.length;) {
    const open = project.indexOf('<!--', at)
    if (open < 0) return out + project.slice(at)
    out += project.slice(at, open)
    const close = project.indexOf('-->', open + 4)
    if (close < 0) return out
    at = close + 3
  }
  return out
}

/**
 * An MSBuild project file's `Include`s (or another `attribute`, such as `Remove`) of items of `type`
 * (`ProjectReference`, `PackageReference`, `Reference`, `Compile`), as written, with MSBuild's backslashes read as `/`.
 */
export const projectItems = (project, type, attribute = 'Include') =>
  [...withoutXmlComments(project).matchAll(new RegExp(`<${type}\\b([^>]*)>`, 'gu'))]
    .map(([, attributes]) => new RegExp(`\\b${attribute}\\s*=\\s*(?:"([^"]*)"|'([^']*)')`, 'u').exec(attributes))
    .filter(Boolean)
    .map(([, double, single]) => (double ?? single).replaceAll('\\', '/'))

/** An MSBuild property's value in a project file, if it sets it. */
export const projectProperty = (project, name) =>
  new RegExp(`<${name}>\\s*([^<]*?)\\s*</${name}>`, 'u').exec(withoutXmlComments(project))?.[1]

/** Whether `code` declares a type named `name`: a class, struct, record, interface, enum or delegate. */
export const declaresType = (code, name) =>
  new RegExp(
    `\\b(?:class|struct|interface|enum|record(?:\\s+(?:class|struct))?)\\s+${escape(name)}\\b|\\bdelegate\\b[^;{(]*\\s${escape(name)}\\s*[<(]`,
    'u',
  ).test(code)

/** The project file in `directory`, if there is one: `{path, text}`. */
export function projectIn(repo, directory) {
  const name = (repo.list(directory) ?? []).find(file => file.endsWith('.csproj'))
  return name ? {path: `${directory}/${name}`, text: repo.read(`${directory}/${name}`) ?? ''} : undefined
}

/** The nearest project file at or above the directory of `file`, inside the repository. */
export function projectOf(repo, file) {
  for (let directory = parent(file); directory; directory = parent(directory)) {
    const project = projectIn(repo, directory)
    if (project) return project
    if (!directory.includes('/')) return undefined
  }
  return undefined
}

/** Directories a project's build writes, never its sources. */
const outputDirectories = new Set(['bin', 'obj'])

/** The `.cs` files under `directory`, its subdirectories but the build's output included, as repository paths. */
export function sourcesUnder(repo, directory) {
  const files = (repo.list(directory) ?? []).filter(name => name.endsWith('.cs')).map(name => `${directory}/${name}`)
  const nested = (repo.directories?.(directory) ?? [])
    .filter(name => !outputDirectories.has(name))
    .flatMap(name => sourcesUnder(repo, `${directory}/${name}`))
  return [...files, ...nested]
}

/**
 * The `.cs` files a `Compile` pattern names under the project at `directory`: a file, a directory's `*.cs`, or every
 * `.cs` below one; undefined for a pattern of another shape, or a file that isn't there.
 */
function sourcesNamed(repo, directory, pattern) {
  const path = normalize(`${directory}/${pattern}`)
  if (path.endsWith('/**/*.cs')) return sourcesUnder(repo, path.slice(0, -'/**/*.cs'.length))
  if (path.endsWith('/*.cs')) {
    return (repo.list(path.slice(0, -'/*.cs'.length)) ?? [])
      .filter(name => name.endsWith('.cs'))
      .map(name => `${path.slice(0, -'*.cs'.length)}${name}`)
  }
  if (!path.includes('*') && repo.read(path) !== undefined) return [path]
  return undefined
}

/**
 * What a project compiles: the `.cs` files under its directory (unless `EnableDefaultCompileItems` is false), and those
 * its `Compile Include`s name, less those its `Compile Remove`s name. `unread` lists the patterns it can't follow.
 */
export function compiledSources(repo, project) {
  const directory = parent(project.path)
  const unread = []
  const named = pattern => {
    const files = sourcesNamed(repo, directory, pattern)
    if (files === undefined) unread.push(normalize(`${directory}/${pattern}`))
    return files ?? []
  }
  const removed = new Set(projectItems(project.text, 'Compile', 'Remove').flatMap(named))
  const defaults = projectProperty(project.text, 'EnableDefaultCompileItems')?.toLowerCase() !== 'false'
  const kept = paths => paths.filter(path => !removed.has(path))
  return {
    own: kept(defaults ? sourcesUnder(repo, directory) : []),
    included: kept(projectItems(project.text, 'Compile').flatMap(named)),
    unread,
  }
}

/** A library's root namespace: its project's `RootNamespace`, else its project file's name. */
export function rootNamespace(repo, library) {
  const project = projectIn(repo, library)
  if (!project) return undefined
  return (
    projectProperty(project.text, 'RootNamespace') ??
    project.path
      .split('/')
      .at(-1)
      .replace(/\.csproj$/u, '')
  )
}

const keywords = new Set(['if', 'for', 'foreach', 'while', 'switch', 'using', 'lock', 'return', 'catch', 'nameof', 'typeof', 'new', 'when'])

/** The index past the `;` that ends an expression body starting at `from`, brackets (a block lambda's) skipped. */
function expressionEnd(code, from) {
  for (let at = from; at < code.length; at++) {
    if ('([{'.includes(code[at])) at = closing(code, at) - 1
    else if (code[at] === ';') return at + 1
  }
  return code.length
}

/** The index past the body of a method whose signature continues at `from`: a block, or an expression body's `;`. */
function methodEnd(code, from) {
  for (let at = from; at < code.length; at++) {
    if (code[at] === '{') return [at, closing(code, at)]
    if (code.startsWith('=>', at)) return [at, expressionEnd(code, at)]
    if ('(['.includes(code[at])) at = closing(code, at) - 1
    if (code[at] === ';') return [at, at]
  }
  return [code.length, code.length]
}

/** Each method of `code` (with comments and literals removed): its name, attributes, body, and text. */
export function csharpMethods(code) {
  const found = [...code.matchAll(/((?:\[[^\]]*\]\s*)*)(?:[\w<>[\],.?]+\s+)+?(\w+)\s*(?:<[^<>()]*>\s*)?\(/gu)]
  return found
    .filter(([, , name]) => !keywords.has(name))
    .map(match => {
      const open = match.index + match[0].length - 1
      const [start, end] = methodEnd(code, closing(code, open))
      return {name: match[2], attributes: match[1], body: code.slice(start, end), text: code.slice(match.index, end)}
    })
}

/** A test attribute of xUnit, NUnit or MSTest, unless it skips the test. */
export const isTest = attributes =>
  /\[\s*(?:Xunit\.)?(?:Fact|Theory|Test|TestCase|TestMethod)\b/u.test(attributes) && !/\bSkip\s*=/u.test(attributes)

/** Whether a method declares `name` itself, as a local or a parameter, so a use of it there isn't the outer one. */
export const csharpShadows = (text, name) => new RegExp(`(?:\\bvar|[\\w>\\]?])\\s+${escape(name)}\\s*(?:[=;,)]|\\bin\\b)`, 'u').test(text)

/** A use of `member` through `name` (`Shop`, `A.B.Shop` or an alias), with any spacing around each dot. */
export const qualifiedUse = (name, member) =>
  new RegExp(`(?<![\\w.])${[...name.split('.'), member].map(escape).join('\\s*\\.\\s*')}(?!\\w)`, 'u')

export {bare}

export {csharpCode} from './csharp-code.mjs'
