// Whether a single quote in a signature opens a string or writes a lifetime.

/**
 * What can come before a single-quoted string (`= ''`, `Literal['a', 'b']`, `value: 'a,b'`, a union's `| 'b'`): a
 * lifetime follows anything else (`&'a`, `+ 'a`), or a `,` or `:` inside a generic (`<'a, 'b>`, `<T: 'static>`).
 */
const beforeString = /[=([{,:|]/u

/** What can come right before a generic's `<` (`Array<T>`, `f<T>`): an operator (`a < b`) follows a space. */
const generic = /[\p{L}\p{N}_$]/u

/** The last non-space character before `at`. */
function previousCharacter(text: string, at: number): string {
  let index = at - 1
  while (index >= 0 && /\s/u.test(text.charAt(index))) index--
  return text.charAt(index)
}

/**
 * Whether a `'` at `at` opens a string: after `=`, `|`, an opening bracket, or a `,` or `:` outside a generic, with a `'` after
 * it on its line. Anywhere else it is a lifetime (`&'a str`, `<'a, 'b>`, `<T: 'static>`).
 */
function opensString(text: string, at: number, innermost: string | undefined): boolean {
  const previous = previousCharacter(text, at)
  if (!beforeString.test(previous) || ((previous === ',' || previous === ':') && innermost === '<')) return false
  return closingQuote(text, at) !== undefined
}

/** Where the string a `'` at `at` opens closes: the next `'` on its line that no backslash escapes. */
function closingQuote(text: string, at: number): number | undefined {
  for (let index = at + 1; index < text.length; index++) {
    const character = text.charAt(index)
    if (character === '\n') return undefined
    if (character === '\\') index++
    else if (character === "'") return index
  }
  return undefined
}

/**
 * Which of a text's characters are in a single-quoted string, its quotes too (`opensString`): a `,` or `;` there is part
 * of a value (`'a,b'`), not a separator. Brackets are followed only to tell a generic's lifetimes (`<'a, 'b>`) apart.
 */
export function singleQuoted(text: string): boolean[] {
  const inside = Array.from({length: text.length}, () => false)
  const open: string[] = []
  for (let at = 0; at < text.length; at++) {
    const character = text.charAt(at)
    const end = character === "'" && opensString(text, at, open.at(-1)) ? closingQuote(text, at) : undefined
    if (end !== undefined) {
      inside.fill(true, at, end + 1)
      at = end
    } else if (character === '<') {
      if (generic.test(text.charAt(at - 1))) open.push(character)
    } else if ('([{'.includes(character)) open.push(character)
    else if (')]}'.includes(character) || (character === '>' && !'-='.includes(text.charAt(at - 1)))) open.pop()
  }
  return inside
}
