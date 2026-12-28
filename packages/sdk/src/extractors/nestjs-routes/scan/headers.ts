// A function's header: the type parameters before its parameter list, and its return type; and the name an expression
// is assigned to, which names a function expression or arrow function bound to it.
import {MAX_TYPE_ARGUMENT_TOKENS} from '../constants.ts'
import {is, isWord, type Token} from '../lexer.ts'
import {closing, skipAngles} from '../syntax.ts'

/** The index of the `<` that opens the type parameters or arguments ending just before `open`, or `open` when none do. */
export function typeListStart(tokens: readonly Token[], open: number): number {
  if (!(open > 0 && is(tokens[open - 1], '>'))) return open
  let depth = 0
  for (let index = open - 1; index >= Math.max(0, open - MAX_TYPE_ARGUMENT_TOKENS); index--) {
    const token = tokens[index]!
    if (is(token, '>')) depth++
    else if (is(token, '<')) {
      depth--
      if (depth === 0) return skipAngles(tokens, index) === open ? index : open
    } else if (is(token, ';')) break
  }
  return open
}

/** The index past a return type annotation (`: Promise<void>`) starting at `from`, or `from` when there is none. */
export function returnTypeEnd(tokens: readonly Token[], from: number): number {
  if (!is(tokens[from], ':')) return from
  let at = from + 1
  for (let token = tokens[at]; token; token = tokens[at]) {
    const objectType = is(token, '{') && ['|', '&', ':'].some(text => is(tokens[at - 1], text))
    if (token.kind === 'ident' || is(token, '.') || is(token, '|') || is(token, '&')) at++
    else if (is(token, '[') || objectType) {
      // A tuple, or an object type where a type starts: `: { ready: boolean }`.
      const close = closing(tokens, at)
      at = close === undefined ? tokens.length : close + 1
    } else if (is(token, '<') && skipAngles(tokens, at) > at) at = skipAngles(tokens, at)
    else break
  }
  return at
}

/**
 * The name the expression starting at `start` is assigned to, an `await` before it allowed: `configure` in
 * `const configure: Configure = …` and `configure = …`, `this.configure` in `this.configure = …`.
 */
export function assigned(tokens: readonly Token[], start: number): string | undefined {
  let at = start - 1
  if (at < 0) return undefined
  if (isWord(tokens[at], 'await')) {
    at--
    if (at < 0) return undefined
  }
  if (!is(tokens[at], '=')) return undefined
  // A declaration's type annotation, `: INestApplication<Server>`, comes between its name and the `=`.
  let end = at
  let angle = 0
  for (let index = at - 1; index >= 0; index--) {
    const token = tokens[index]!
    if (is(token, '>')) angle++
    else if (is(token, '<')) angle = Math.max(0, angle - 1)
    else if (is(token, ':') && angle === 0) {
      end = index
      break
    } else if (angle === 0 && token.kind !== 'ident' && !is(token, '.') && !is(token, '|') && !is(token, '&')) break
  }
  let first = end - 1
  if (first < 0 || tokens[first]!.kind !== 'ident') return undefined
  while (first >= 2 && is(tokens[first - 1], '.') && tokens[first - 2]!.kind === 'ident') first -= 2
  const member = first > 0 && (is(tokens[first - 1], '.') || is(tokens[first - 1], '?.'))
  const declared = first > 0 && ['const', 'let', 'var'].some(word => isWord(tokens[first - 1], word))
  if (member || (end < at && !declared)) return undefined
  return tokens
    .slice(first, end)
    .filter(token => token.kind === 'ident')
    .map(token => token.text)
    .join('.')
}
