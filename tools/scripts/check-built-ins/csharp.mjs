// Readers of C# source and MSBuild project files for the built-ins check (../check-built-ins.mjs), from text, without
// the .NET SDK: code with its comments and literals removed, `using` directives, namespaces, methods and test cases,
// and a project's references. MSBuild can add references through Directory.Build.props, targets and imports, so a
// project file alone isn't the reference set: the .NET job checks the references MSBuild evaluates too.
import {bare, closing, escape} from './bodies.mjs'
import {normalize, parent} from './paths.mjs'

/** The index of `needle` in `text` from `from`, plus `past`, or the text's end when it isn't there. */
function until(text, needle, from, past = 0) {
  const at = text.indexOf(needle, from)
  return at < 0 ? text.length : at + past
}

/** The length of the run of `character` at `at`. */
function run(source, at, character) {
  let end = at
  while (source[end] === character) end++
  return end - at
}

/** The index just past a raw string literal (`"""…"""`, three or more quotes) that opens at `at`. */
function rawStringEnd(source, at) {
  const quotes = run(source, at, '"')
  return until(source, '"'.repeat(quotes), at + quotes, quotes)
}

/** The index just past a verbatim string (`@"…"`, `""` an escaped quote) whose quote is at `at`. */
function verbatimEnd(source, at) {
  for (let index = at + 1; index < source.length; index++) {
    if (source[index] !== '"') continue
    if (source[index + 1] === '"') index++
    else return index + 1
  }
  return source.length
}

/** The index just past a regular string or character literal whose delimiter is at `at`. */
function quotedEnd(source, at) {
  const delimiter = source[at]
  for (let index = at + 1; index < source.length; index++) {
    if (source[index] === '\\') index++
    else if (source[index] === delimiter || source[index] === '\n') return index + 1
  }
  return source.length
}

/** Where the comment at `at` ends: undefined when `at` starts none. */
function comment(source, at) {
  const two = source.slice(at, at + 2)
  if (two === '//') return until(source, '\n', at)
  if (two === '/*') return until(source, '*/', at + 2, 2)
  return undefined
}

/** Where the literal at `at` ends: undefined when `at` starts none. */
function literal(source, at) {
  // A string's prefixes: `$` (interpolated, its holes removed with it) and `@` (verbatim), in either order.
  const prefix = /^[$@]*/u.exec(source.slice(at, at + 4))[0]
  const quote = at + prefix.length
  if (source[quote] === '"') {
    if (run(source, quote, '"') >= 3) return rawStringEnd(source, quote)
    return prefix.includes('@') ? verbatimEnd(source, quote) : quotedEnd(source, quote)
  }
  if (!prefix && source[at] === "'") return quotedEnd(source, at)
  return undefined
}

/** C# code with its comments, strings and characters blanked out (newlines kept), so what is left is code. */
export function csharpCode(source) {
  let code = ''
  for (let at = 0; at < source.length;) {
    // A comment starts anywhere; a literal not right after an identifier, which no quote or prefix continues.
    const end = comment(source, at) ?? (/\w/u.test(source[at - 1] ?? '') ? undefined : literal(source, at))
    if (end === undefined) {
      code += source[at++]
      continue
    }
    code += source.slice(at, end).replaceAll(/[^\n]/gu, ' ')
    at = end
  }
  return code
}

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

/** An MSBuild project file's `Include`s of items of `type` (`ProjectReference`, `PackageReference`), as written. */
export const projectItems = (project, type) =>
  [...project.replaceAll(/<!--[\s\S]*?-->/gu, '').matchAll(new RegExp(`<${type}\\b([^>]*)>`, 'gu'))]
    .map(([, attributes]) => /\bInclude\s*=\s*(?:"([^"]*)"|'([^']*)')/u.exec(attributes))
    .filter(Boolean)
    .map(([, double, single]) => double ?? single)

/** An MSBuild property's value in a project file, if it sets it. */
export const projectProperty = (project, name) =>
  new RegExp(`<${name}>\\s*([^<]*?)\\s*</${name}>`, 'u').exec(project.replaceAll(/<!--[\s\S]*?-->/gu, ''))?.[1]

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
 * What a project compiles: the `.cs` files under its directory, and those its `Compile Include`s name (a file, or a
 * directory's `*.cs`, or every `.cs` below it). `unread` lists the includes it can't follow, such as a pattern of another shape.
 */
export function compiledSources(repo, project) {
  const directory = parent(project.path)
  const included = projectItems(project.text, 'Compile').map(include => normalize(`${directory}/${include.replaceAll('\\', '/')}`))
  const unread = []
  const files = included.flatMap(path => {
    if (path.endsWith('/**/*.cs')) return sourcesUnder(repo, path.slice(0, -'/**/*.cs'.length))
    if (path.endsWith('/*.cs')) {
      return (repo.list(path.slice(0, -'/*.cs'.length)) ?? [])
        .filter(name => name.endsWith('.cs'))
        .map(name => `${path.slice(0, -'*.cs'.length)}${name}`)
    }
    if (!path.includes('*') && repo.read(path) !== undefined) return [path]
    unread.push(path)
    return []
  })
  return {own: sourcesUnder(repo, directory), included: files, unread}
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
