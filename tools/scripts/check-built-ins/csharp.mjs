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

/** Spaces for `text`, its newlines kept: what a comment or a literal's text leaves of itself in code. */
const blank = text => text.replaceAll(/[^\n]/gu, ' ')

/** Where a string literal that isn't interpolated, its quote at `quote`, ends. */
function stringEnd(source, quote, verbatim) {
  if (run(source, quote, '"') >= 3) return rawStringEnd(source, quote)
  return verbatim ? verbatimEnd(source, quote) : quotedEnd(source, quote)
}

/**
 * The comment or literal at `at`, masked: `[end, masked]`, or undefined when `at` starts none. A literal's text is
 * blanked, but an interpolated string's holes (`$"{Shop.Defaults}"`) are code, kept with their own literals masked.
 */
function masked(source, at) {
  const commentEnd = comment(source, at)
  if (commentEnd !== undefined) return [commentEnd, blank(source.slice(at, commentEnd))]
  // A literal starts only where no identifier continues: no quote or prefix right after one.
  if (/\w/u.test(source[at - 1] ?? '')) return undefined
  // A string's prefixes: `$` (interpolated; a raw string's holes take as many braces) and `@` (verbatim).
  const prefix = /^[$@]*/u.exec(source.slice(at, at + 8))[0]
  const quote = at + prefix.length
  if (source[quote] === '"') {
    const dollars = prefix.split('').filter(character => character === '$').length
    if (dollars > 0) return interpolated(source, at, quote, prefix.includes('@'), dollars)
    const end = stringEnd(source, quote, prefix.includes('@'))
    return [end, blank(source.slice(at, end))]
  }
  if (!prefix && source[at] === "'") {
    const end = quotedEnd(source, at)
    return [end, blank(source.slice(at, end))]
  }
  return undefined
}

/**
 * An interpolated string from `at`, its quote at `quote`: `[end, masked]`, its text blanked and each hole's code kept.
 * A hole opens with `{`, or a raw string's as many braces as its `$`s; in a regular or verbatim one `{{` is a brace.
 */
function interpolated(source, at, quote, verbatim, dollars) {
  const quotes = run(source, quote, '"')
  const raw = quotes >= 3
  const opened = quote + (raw ? quotes : 1)
  let out = blank(source.slice(at, opened))
  for (let index = opened; index < source.length;) {
    if (raw && source.startsWith('"'.repeat(quotes), index)) return [index + quotes, out + blank('"'.repeat(quotes))]
    const character = source[index]
    if (!raw && character === '"' && !(verbatim && source[index + 1] === '"')) return [index + 1, `${out} `]
    if (!raw && !verbatim && character === '\n') return [index + 1, `${out}\n`]
    // An escape, `""` in a verbatim string, or a run of braces too short to open a hole is text.
    const escaped = (!raw && !verbatim && character === '\\') || (verbatim && character === '"')
    // In a regular or verbatim string, an odd run of braces is escaped pairs and then a hole's opener.
    const braces = run(source, index, '{')
    const hole = raw ? braces >= dollars : braces % 2 === 1
    if (escaped || (braces > 0 && !hole)) {
      const width = escaped ? 2 : braces
      out += blank(source.slice(index, index + width))
      index += width
      continue
    }
    if (hole) {
      const [code, close] = codeUntilClose(source, index + braces)
      const closers = raw ? dollars : 1
      out += blank(source.slice(index, index + braces)) + code + blank(source.slice(close, close + closers))
      index = close + closers
      continue
    }
    out += blank(character)
    index++
  }
  return [source.length, out]
}

/**
 * Code from `at` up to the `}` that closes an interpolation hole: `[masked, index of that brace]`. The hole's format
 * (after a `:` outside any bracket, not a `::` qualifier) is text, so it is masked too.
 */
function codeUntilClose(source, at) {
  let out = ''
  let depth = 0
  for (let index = at; index < source.length;) {
    const literal = masked(source, index)
    if (literal) {
      out += literal[1]
      index = literal[0]
      continue
    }
    const character = source[index]
    if (character === '}' && depth === 0) return [out, index]
    const qualifier = source[index + 1] === ':' || source[index - 1] === ':'
    if (character === ':' && depth === 0 && !qualifier) {
      const close = until(source, '}', index)
      return [out + blank(source.slice(index, close)), close]
    }
    if ('([{'.includes(character)) depth++
    if (')]}'.includes(character)) depth--
    out += character
    index++
  }
  return [out, source.length]
}

/** C# code with its comments, strings and characters blanked out (newlines kept), so what is left is code. */
export function csharpCode(source) {
  let code = ''
  for (let at = 0; at < source.length;) {
    const literal = masked(source, at)
    if (literal) {
      code += literal[1]
      at = literal[0]
    } else code += source[at++]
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
