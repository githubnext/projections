// PHP source as code for the built-ins check (languages/php.mjs): its comments and strings' text blanked out (lengths
// and newlines kept), and what a file declares, imports and runs as tests, from text, without PHP.
import {closing} from './bodies.mjs'

/** Spaces for `text`, its newlines kept: what a comment or a string's text leaves of itself in code. */
const blank = text => text.replaceAll(/[^\n]/gu, ' ')

/** The index just past the quoted string whose quote is at `at`; an escaped character never closes one. */
function quotedEnd(source, at) {
  for (let index = at + 1; index < source.length; index++) {
    if (source[index] === '\\') index++
    else if (source[index] === source[at]) return index + 1
  }
  return source.length
}

/** A heredoc or nowdoc's opening at `at` (`<<<ID`, `<<<"ID"`, `<<<'ID'` then a newline): its label and where its text starts. */
const heredocOpening = /<<<[ \t]*(["']?)([A-Za-z_]\w*)\1\r?\n/uy

/** `source` with its comments and strings' text blanked out: a string keeps its delimiters, so it is still one. */
export function phpCode(source) {
  let code = ''
  let at = 0
  while (at < source.length) {
    const two = source.slice(at, at + 2)
    heredocOpening.lastIndex = at
    const heredoc = heredocOpening.exec(source)
    if (two === '//' || (source[at] === '#' && source[at + 1] !== '[')) {
      const end = source.indexOf('\n', at)
      const stop = end < 0 ? source.length : end
      code += blank(source.slice(at, stop))
      at = stop
    } else if (two === '/*') {
      const end = source.indexOf('*/', at + 2)
      const stop = end < 0 ? source.length : end + 2
      code += blank(source.slice(at, stop))
      at = stop
    } else if (source[at] === '"' || source[at] === "'") {
      const end = quotedEnd(source, at)
      code += source[at] + blank(source.slice(at + 1, end - 1)) + source.slice(Math.max(at + 1, end - 1), end)
      at = end
    } else if (heredoc) {
      const closing = new RegExp(`\\n[ \\t]*${heredoc[2]}\\b`, 'u').exec(source.slice(heredocOpening.lastIndex - 1))
      const end = closing ? heredocOpening.lastIndex - 1 + closing.index + closing[0].length : source.length
      code += blank(source.slice(at, end))
      at = end
    } else {
      code += source[at]
      at++
    }
  }
  return code
}

/** The namespace `code` declares first, or `''` for the global namespace. */
export const phpNamespace = code => /(?<![\w\\])namespace\s+([\w\\]+)\s*[;{]/u.exec(code)?.[1] ?? ''

/** The parts of `code` outside braces: a file's top level, where `use` imports and a statement that runs are. */
function topLevel(code) {
  let depth = 0
  let out = ''
  for (const character of code) {
    if (character === '{') depth++
    out += depth === 0 ? character : character === '\n' ? '\n' : ' '
    if (character === '}') depth = Math.max(0, depth - 1)
  }
  return out
}

/**
 * The names `code` imports at its top level (`use A\B;`, `use A\B as C;`, `use A\{B, C as D};`, `use function A\f;`):
 * `{name, local}`, `name` fully qualified without its leading `\`.
 */
export function phpUses(code) {
  const found = []
  for (const [, kind, prefix, group, single] of topLevel(code).matchAll(
    /(?<=^|;|\})\s*use\s+(?:(function|const)\s+)?(?:([\w\\]+)\\\{([^}]*)\}|([^;{]+))\s*;/gmu,
  )) {
    const parts = group === undefined ? [single] : group.split(',').map(part => `${prefix}\\${part.trim()}`)
    for (const part of parts.filter(part => part.trim() && !part.endsWith('\\'))) {
      const [name, alias] = part.trim().split(/\s+as\s+/u)
      const qualified = name.replace(/^\\/u, '')
      found.push({name: qualified, local: alias ?? qualified.split('\\').pop(), kind: kind ?? 'class'})
    }
  }
  return found
}

/**
 * What `code` (`source` as `phpCode` gives it) requires or includes: each path relative to the file's directory, for a
 * path written `__DIR__ . '…'`, else undefined.
 */
export function phpRequires(source, code) {
  return [...code.matchAll(/(?<![\w$])(?:require|include)(?:_once)?\b([^;]*);/gu)].map(found => {
    const start = found.index + found[0].length - found[1].length - 1
    const written = source.slice(start, start + found[1].length)
    return /^\s*\(?\s*__DIR__\s*\.\s*(['"])([^'"]*)\1\s*\)?\s*$/u.exec(written)?.[2]
  })
}

/** A class-like declaration: its keyword and name. */
const typeDeclaration = /(?<![\w$>:])(class|interface|trait|enum)\s+([A-Za-z_]\w*)/gu

/** The class-like types `code` declares, by name, with where each is: `{name, kind, open, end}`. */
export function phpTypes(code) {
  return [...code.matchAll(typeDeclaration)]
    .filter(found => !/new\s*$/u.test(code.slice(0, found.index)))
    .map(found => {
      const open = code.indexOf('{', found.index)
      return {name: found[2], kind: found[1], open, end: open < 0 ? code.length : closing(code, open)}
    })
}

/** A function or method declaration: its modifiers and name. */
const functionDeclaration = /((?:(?:public|protected|private|static|final|abstract)\s+)*)function\s+&?\s*([A-Za-z_]\w*)\s*\(/gu

/** The functions and methods `code` declares: `{name, modifiers, body, text}`, `text` its signature and body together. */
export function phpFunctions(code) {
  return [...code.matchAll(functionDeclaration)].map(found => {
    const parameters = found.index + found[0].length - 1
    let at = closing(code, parameters)
    while (at < code.length && code[at] !== '{' && code[at] !== ';') at++
    const end = code[at] === '{' ? closing(code, at) : at
    return {name: found[2], modifiers: found[1].trim().split(/\s+/u).filter(Boolean), body: code.slice(at, end), text: code.slice(found.index, end)}
  })
}

/** Whether `text`, a function, declares `name` itself, as a parameter or a closure's: no closure in PHP takes a function's name. */
export const phpShadows = () => false

/** Whether code outside any class-like or function body runs something: a top-level statement other than declarations. */
export function phpRunsAtTopLevel(code) {
  const statements = topLevel(code)
    .replace(/<\?php/u, '')
    .split(/[;}]/u)
    .map(statement => statement.trim())
    .filter(Boolean)
  return statements.some(
    statement =>
      !/^(?:declare\s*\(|namespace\b|use\b|(?:(?:final|abstract|readonly)\s+)*(?:class|interface|trait|enum)\b|function\b|const\b|#\[)/u.test(
        statement,
      ),
  )
}
