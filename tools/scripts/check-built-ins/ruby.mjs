// Ruby source read as text, for the built-ins check's Ruby adapter (languages/ruby.mjs), without an interpreter: its
// code with comments and literals blanked, its requires, its methods, and the gem a library is in.
import {parent} from './paths.mjs'

/** `text` blanked to spaces, its newlines kept. */
const blank = text => text.replaceAll(/[^\n]/gu, ' ')

/**
 * Whether `<<` at `at` opens a heredoc rather than shifting: a `~` or `-` or a quoted name opens one; a bare name only
 * where no operand comes before it (`x <<NAME` shifts).
 */
function heredocAt(source, at, [, sigil, quote]) {
  if (sigil || quote) return true
  const before = source.slice(0, at).trimEnd().at(-1) ?? ''
  return !/[\w)\]}"']/u.test(before)
}

/** The closing delimiter of a `%w[…]`-style literal opened by `open`. */
const closers = {'(': ')', '[': ']', '{': '}', '<': '>'}

/** The index just past a quoted literal that opens at `at` with `quote` and closes with `close`, nesting `quote` when it differs. */
function literalEnd(source, at, quote, close) {
  let depth = 1
  let end = at + 1
  while (end < source.length && depth) {
    if (source[end] === '\\') end++
    else if (close !== quote && source[end] === quote) depth++
    else if (source[end] === close) depth--
    end++
  }
  return Math.min(end, source.length)
}

/**
 * `source` with every comment (`#…` and `=begin`…`=end`), string and symbol literal (quoted, `%w[…]`-style and heredoc
 * bodies) blanked to spaces, newlines kept, so names, `end`s and line numbers are code's. A regular expression literal
 * stays, as a name or operator would.
 */
export function rubyCode(source) {
  let out = ''
  let at = 0
  // Heredoc terminators whose bodies start on the next line, in order.
  const heredocs = []
  while (at < source.length) {
    const character = source[at]
    const lineStart = at === 0 || source[at - 1] === '\n'
    if (lineStart && source.startsWith('=begin', at)) {
      const close = /^=end\b[^\n]*/mu.exec(source.slice(at + 1))
      const stop = close ? at + 1 + close.index + close[0].length : source.length
      out += blank(source.slice(at, stop))
      at = stop
      continue
    }
    if (character === '\n' && heredocs.length) {
      out += '\n'
      at++
      while (heredocs.length) {
        const {name, indented} = heredocs.shift()
        const terminator = new RegExp(`^${indented ? '[ \\t]*' : ''}${name}[ \\t]*$`, 'mu')
        const close = terminator.exec(source.slice(at))
        const stop = close ? at + close.index + close[0].length : source.length
        out += blank(source.slice(at, stop))
        at = stop
      }
      continue
    }
    if (character === '#') {
      const end = source.indexOf('\n', at)
      const stop = end < 0 ? source.length : end
      out += ' '.repeat(stop - at)
      at = stop
      continue
    }
    const heredoc = /^<<([~-]?)(["'\x60]?)([A-Za-z_]\w*)\2/u.exec(source.slice(at, at + 80))
    if (heredoc && heredocAt(source, at, heredoc)) {
      heredocs.push({name: heredoc[3], indented: heredoc[1] !== ''})
      out += ' '.repeat(heredoc[0].length)
      at += heredoc[0].length
      continue
    }
    const percent = /^%[qQwWiIs]?([([{<])/u.exec(source.slice(at, at + 3))
    if (percent && !/[\w)\]]/u.test(source[at - 1] ?? '')) {
      const open = percent[1]
      const end = literalEnd(source, at + percent[0].length - 1, open, closers[open])
      out += blank(source.slice(at, end))
      at = end
      continue
    }
    if ((character === '"' || character === "'" || character === '`') && source[at - 1] !== '?') {
      const end = literalEnd(source, at, character, character)
      out += blank(source.slice(at, end))
      at = end
      continue
    }
    // A symbol: `:name`, never a `::` path or a ternary's colon.
    const symbol = /^:[A-Za-z_]\w*[?!=]?/u.exec(source.slice(at))
    if (symbol && source[at - 1] !== ':' && source[at + 1] !== ':' && !/\w/u.test(source[at - 1] ?? '')) {
      out += ' '.repeat(symbol[0].length)
      at += symbol[0].length
      continue
    }
    out += character
    at++
  }
  return out
}

/** Each `require`, `require_relative`, `load` or `autoload` of a literal path in `source`: `[{kind, path, index}]`. */
export function rubyRequires(source) {
  const code = rubyCode(source)
  const found = []
  for (const match of source.matchAll(/(?<![\w.])(require_relative|require|load|autoload)[ \t(]*(?::\w+\s*,\s*)?(["'])([^"'\n]+)\2/gu)) {
    // Code, not a comment or a string that mentions one.
    if (code.slice(match.index, match.index + match[1].length) !== match[1]) continue
    found.push({kind: match[1], path: match[3], index: match.index})
  }
  return found
}

/**
 * The methods `code` (from `rubyCode`) defines: `[{name, singleton, indent, index, text, body}]`, each body up to the
 * `end` at its `def`'s indentation, or the rest of its line for an endless method.
 */
export function rubyMethods(code) {
  const methods = []
  for (const match of code.matchAll(/^([ \t]*)def[ \t]+(self\.)?([A-Za-z_]\w*[?!=]?)/gmu)) {
    const indent = match[1].length
    const after = match.index + match[0].length
    const line = code.indexOf('\n', after)
    const lineEnd = line < 0 ? code.length : line
    const endless = /^[ \t]*(?:\([^)]*\)[ \t]*)?=(?![=~])/u.test(code.slice(after, lineEnd))
    let end = lineEnd
    if (!endless) {
      const close = new RegExp(`^[ \\t]{${indent}}end\\b`, 'mu').exec(code.slice(lineEnd))
      end = close ? lineEnd + close.index + close[0].length : code.length
    }
    methods.push({
      name: match[3],
      singleton: Boolean(match[2]),
      indent,
      index: match.index,
      text: code.slice(match.index, end),
      body: code.slice(after, end),
    })
  }
  return methods
}

/** Whether `text` (a method's) binds `name` itself, as a parameter or a local assignment. */
export function rubyShadows(text, name) {
  const header = /^[^\n]*/u.exec(text)?.[0] ?? ''
  const parameters = /\(([^)]*)\)/u.exec(header)?.[1] ?? ''
  const at = `(?<![\\w.:@$])${name.replaceAll(/[.*+?^${}()|[\]\\]/gu, '\\$&')}(?!\\w)`
  return new RegExp(at, 'u').test(parameters) || new RegExp(`${at}\\s*=(?![=~>])`, 'u').test(text.slice(header.length))
}

/** The gem a directory is in: the nearest directory above it with a `*.gemspec`, `{root, path, text}`, or undefined. */
export function rubyGem(repo, directory) {
  for (let at = directory; at && at !== '.'; at = parent(at)) {
    const spec = (repo.list(at) ?? []).find(name => name.endsWith('.gemspec'))
    if (spec) return {root: at, path: `${at}/${spec}`, text: repo.read(`${at}/${spec}`) ?? ''}
    if (!at.includes('/')) break
  }
  return undefined
}

/** The require path of a library (a directory with its `.rb` file beside it) in its gem's `lib/`, or undefined. */
export function rubyRequirePath(repo, library) {
  const gem = rubyGem(repo, library)
  if (!gem || !library.startsWith(`${gem.root}/lib/`)) return undefined
  return library.slice(gem.root.length + '/lib/'.length)
}

/** The `.rb` files of a library, as repository paths: its own file beside its directory, and every one within it. */
export function rubySources(repo, library, within = library) {
  const files = within === library && repo.read(`${library}.rb`) !== undefined ? [`${library}.rb`] : []
  files.push(...(repo.list(within) ?? []).filter(name => name.endsWith('.rb')).map(name => `${within}/${name}`))
  for (const name of repo.directories?.(within) ?? []) files.push(...rubySources(repo, library, `${within}/${name}`))
  return files
}

/** The module name a file's base name declares by Ruby's convention: `active_record` for `ActiveRecord`. */
export const rubyConstant = name =>
  name
    .split('_')
    // eslint-disable-next-line words/no-derived-casing -- an identifier's case in a language that requires it, not a word's
    .map(part => part.charAt(0).toUpperCase() + part.slice(1))
    .join('')

/**
 * The module `code` declares under its file's base name `name` (`schema.rb`'s `Schema`), qualified by the modules it
 * is nested in (`GitHubNext::Projections::Rails::Schema`), with where it is declared: `{name, index}`, or undefined.
 */
export function rubyModule(code, name) {
  const expected = rubyConstant(name)
  const stack = []
  for (const match of code.matchAll(/^([ \t]*)(?:(module|class)[ \t]+([A-Z][\w:]*)|end\b)/gmu)) {
    const indent = match[1].length
    if (!match[2]) {
      if (stack.at(-1)?.indent === indent) stack.pop()
      continue
    }
    while (stack.length && stack.at(-1).indent >= indent) stack.pop()
    stack.push({indent, name: match[3]})
    if (match[2] === 'module' && match[3].split('::').at(-1) === expected) {
      return {name: stack.map(({name: part}) => part).join('::'), index: match.index}
    }
  }
  return undefined
}
