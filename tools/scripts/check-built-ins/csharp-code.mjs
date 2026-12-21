// C# source as code for the built-ins check (./csharp.mjs): its comments and literals blanked out, newlines and
// lengths kept, an interpolated string's holes kept as the code they are.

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
