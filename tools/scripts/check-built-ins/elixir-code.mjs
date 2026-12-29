// Elixir source read as text, for the built-ins check's Elixir adapter (languages/elixir.mjs), without Elixir: code with
// its comments, strings, charlists and sigils blanked, its modules, its functions and test blocks, and the modules it
// names. Sources are read as `mix format` writes them, so a block's extent is its indentation.

/** The closing delimiter of a sigil opened with `open`. */
const sigilClose = {'(': ')', '[': ']', '{': '}', '<': '>', '"': '"', "'": "'", '|': '|', '/': '/'}

/** `text` blanked to spaces, its newlines kept. */
const blank = text => text.replaceAll(/[^\n]/gu, character => ' '.repeat(character.length))

/**
 * The index past a literal opening at `at` with `quote` (a heredoc's three), escapes skipped. An interpolation's code is
 * blanked with the literal: what a string holds is never a module the code names.
 */
function literalEnd(source, at, quote, escapes = true) {
  const triple = (quote === '"' || quote === "'") && source.startsWith(quote.repeat(3), at)
  const close = triple ? quote.repeat(3) : quote
  let end = at + (triple ? 3 : 1)
  while (end < source.length && !source.startsWith(close, end)) {
    if (source[end] === '\\' && escapes) end++
    end++
  }
  return Math.min(source.length, end + close.length)
}

/** `source` with every comment and literal (strings, charlists, heredocs, sigils) blanked to spaces, newlines kept. */
export function elixirCode(source) {
  let out = ''
  let at = 0
  while (at < source.length) {
    const character = source[at]
    const previous = source[at - 1] ?? ''
    if (character === '#' && previous !== '?') {
      const end = source.indexOf('\n', at)
      const stop = end < 0 ? source.length : end
      out += ' '.repeat(stop - at)
      at = stop
      continue
    }
    // `?"` and `?'` are characters, not the start of a string.
    if ((character === '"' || character === "'") && previous !== '?') {
      const end = literalEnd(source, at, character)
      out += blank(source.slice(at, end))
      at = end
      continue
    }
    const sigil = /^~([a-z]|[A-Z]+)(["'([{<|/])/u.exec(source.slice(at, at + 12))
    if (sigil) {
      const open = at + 1 + sigil[1].length
      const delimiter = sigil[2]
      const quoted = delimiter === '"' || delimiter === "'"
      const end = quoted
        ? literalEnd(source, open, delimiter, sigil[1] === sigil[1].toLowerCase())
        : literalEnd(source.slice(0, open) + sigilClose[delimiter] + source.slice(open + 1), open, sigilClose[delimiter])
      const modifiers = /^[A-Za-z0-9]*/u.exec(source.slice(end))[0]
      out += blank(source.slice(at, end + modifiers.length))
      at = end + modifiers.length
      continue
    }
    out += character
    at++
  }
  return out
}

/** The indentation of a line: its leading spaces. */
const indentOf = line => /^[ \t]*/u.exec(line)[0].length

/** The index where the block opening on the line at `index` (indented `indent`) ends: after its `end`, or its line. */
function blockEnd(code, index, indent) {
  const lineEnd = code.indexOf('\n', index)
  if (lineEnd < 0) return code.length
  // A one-line block (`def f, do: x`) is its line, and the lines after it indented deeper.
  let end = lineEnd
  let next = lineEnd + 1
  while (next < code.length) {
    const stop = next + code.slice(next).split('\n', 1)[0].length
    const line = code.slice(next, stop)
    if (line.trim() && indentOf(line) <= indent) {
      if (indentOf(line) === indent && /^\s*end\b/u.test(line)) end = stop
      break
    }
    end = stop
    next = stop + 1
  }
  return end
}

/**
 * Each function of `code` (blanked by `elixirCode`) and each ExUnit `test` block: `{name, kind, body, text, indent,
 * index}`, `kind` `def`, `defp`, `defmacro`, `defmacrop` or `test`, `body` what follows its head.
 */
export function elixirFunctions(code) {
  const found = []
  for (const match of code.matchAll(/^([ \t]*)(defp?|defmacrop?)[ \t]+([a-z_]\w*[?!]?)/gmu)) {
    const indent = match[1].length
    const end = blockEnd(code, match.index, indent)
    found.push({
      name: match[3],
      kind: match[2],
      body: code.slice(match.index + match[0].length, end),
      text: code.slice(match.index, end),
      indent,
      index: match.index,
    })
  }
  for (const match of code.matchAll(/^([ \t]*)test[ \t]+\S/gmu)) {
    const indent = match[1].length
    const end = blockEnd(code, match.index, indent)
    found.push({
      name: 'test',
      kind: 'test',
      body: code.slice(match.index, end),
      text: code.slice(match.index, end),
      indent,
      index: match.index,
    })
  }
  return found
}

/**
 * The modules `source` defines (`defmodule Name do`), each `{name, public}`, a nested one by its full name (`A.B` for
 * `defmodule B` inside `defmodule A`): public unless its `@moduledoc` is `false`.
 */
export function elixirModules(source) {
  const code = elixirCode(source)
  const open = []
  return [...code.matchAll(/^([ \t]*)defmodule[ \t]+([A-Z][\w.]*)/gmu)].map(match => {
    const indent = match[1].length
    const end = blockEnd(code, match.index, indent)
    while (open.length && open.at(-1).end <= match.index) open.pop()
    const name = open.length ? `${open.at(-1).name}.${match[2]}` : match[2]
    open.push({name, end})
    // Its own `@moduledoc`, a line indented one level in, not a nested module's.
    const own = new RegExp(`^[ \\t]{${indent + 2}}@moduledoc[ \\t]+false\\b`, 'mu')
    return {name, public: !own.test(code.slice(match.index, end))}
  })
}

/** The modules `code` (blanked) names: dotted capitalized names, each once. */
export function elixirReferences(code) {
  return [...new Set([...code.matchAll(/(?<![\w.@:])([A-Z]\w*(?:\.[A-Z]\w*)*)/gu)].map(([, name]) => name))]
}

/**
 * The short names `code` (blanked) aliases first-party modules by: `alias A.B` (`B`), `alias A.B, as: C` and
 * `alias A.{B, C}`, as `{short, module}`.
 */
export function elixirAliases(code) {
  const found = []
  for (const match of code.matchAll(/\balias[ \t]+([A-Z]\w*(?:\.[A-Z]\w*)*)(?:\.\{([^}]*)\}|,[ \t]*as:[ \t]*([A-Z]\w*))?/gu)) {
    const [, module, group, as] = match
    if (group) {
      for (const name of group
        .split(',')
        .map(part => part.trim())
        .filter(Boolean)) {
        found.push({short: name.split('.').at(-1), module: `${module}.${name}`})
      }
    } else {
      found.push({short: as ?? module.split('.').at(-1), module})
    }
  }
  return found
}

/** The module a name in `code` stands for, its first segment expanded by the aliases `code` declares. */
export function elixirResolve(name, aliases) {
  const [head, ...rest] = name.split('.')
  const alias = aliases.find(({short}) => short === head)
  return alias ? [alias.module, ...rest].join('.') : name
}

/** The `.ex` files under `directory`, as repository paths. */
export function elixirSources(repo, directory) {
  const files = (repo.list(directory) ?? []).filter(name => name.endsWith('.ex')).map(name => `${directory}/${name}`)
  for (const name of repo.directories?.(directory) ?? []) files.push(...elixirSources(repo, `${directory}/${name}`))
  return files
}
