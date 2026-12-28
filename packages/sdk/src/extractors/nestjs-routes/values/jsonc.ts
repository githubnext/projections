// tsconfig files' JSON, which allows comments and trailing commas, and the order its `compilerOptions.paths` patterns are
// written in.
import {whiteSpace} from '../lexer.ts'

/** `text`, a tsconfig's JSON with comments and trailing commas, as plain JSON. */
export function plain(text: string): string {
  const characters = Array.from(text.startsWith('\ufeff') ? text.slice(1) : text)
  const kept: string[] = []
  let string = false
  for (let index = 0; index < characters.length; index++) {
    const character = characters[index]!
    const next = characters[index + 1]
    if (string) {
      kept.push(character)
      if (character === '\\' && next !== undefined) {
        kept.push(next)
        index++
      } else if (character === '"') string = false
    } else if (character === '/' && next === '/') {
      while (index + 1 < characters.length && characters[index + 1] !== '\n') index++
    } else if (character === '/' && next === '*') index = commentEnd(characters, index + 2)
    else {
      string = character === '"'
      kept.push(character)
    }
  }
  return withoutTrailingCommas(kept)
}

/** The index of the `/` that ends a block comment whose text starts at `from`, or the last index when none does. */
function commentEnd(characters: readonly string[], from: number): number {
  let previous = ' '
  for (let index = from; index < characters.length; index++) {
    if (previous === '*' && characters[index] === '/') return index
    previous = characters[index]!
  }
  return characters.length
}

/** `characters` as text, without each comma before a closing bracket, past any whitespace: a trailing comma. */
function withoutTrailingCommas(characters: readonly string[]): string {
  let json = ''
  let string = false
  let escaped = false
  for (const [index, character] of characters.entries()) {
    if (string) {
      string = escaped || character !== '"'
      escaped = !escaped && character === '\\'
    } else if (character === '"') string = true
    else if (character === ',') {
      const next = characters.slice(index + 1).find(each => !whiteSpace(each))
      if (next === '}' || next === ']') continue
    }
    json += character
  }
  return json
}

/** Reads JSON text's structure, to find keys in the order they are written. */
class Keys {
  readonly #text: string
  #at = 0

  constructor(text: string) {
    this.#text = text
  }

  #space(): void {
    while (/[ \t\n\r]/u.test(this.#text.charAt(this.#at))) this.#at++
  }

  #expect(character: string): void {
    this.#space()
    if (this.#text.charAt(this.#at) !== character) throw new SyntaxError(`expected ${character}`)
    this.#at++
  }

  /** A string's value. */
  #string(): string {
    this.#space()
    const start = this.#at
    this.#expect('"')
    for (let character = this.#text.charAt(this.#at); character !== '"'; character = this.#text.charAt(this.#at)) {
      if (!character) throw new SyntaxError('unterminated string')
      this.#at += character === '\\' ? 2 : 1
    }
    this.#at++
    return JSON.parse(this.#text.slice(start, this.#at)) as string
  }

  /** Skips a value. */
  #skip(): void {
    this.#space()
    const character = this.#text.charAt(this.#at)
    if (character === '"') this.#string()
    else if (character === '{') this.#object([])
    else if (character === '[') {
      this.#at++
      this.#space()
      if (this.#text.charAt(this.#at) === ']') {
        this.#at++
        return
      }
      for (;;) {
        this.#skip()
        this.#space()
        if (this.#text.charAt(this.#at) === ']') break
        this.#expect(',')
      }
      this.#at++
    } else {
      const end = /^-?[\w.+-]+/u.exec(this.#text.slice(this.#at))
      if (!end) throw new SyntaxError('expected a value')
      this.#at += end[0].length
    }
  }

  /**
   * Reads the object here: the keys, in order, of the object the keys `path` holds lead to from it (the last such
   * object, as a later key wins), every key when `path` is empty, or none when they lead nowhere.
   */
  #object(path: readonly string[]): string[] {
    this.#expect('{')
    let keys: string[] = []
    this.#space()
    if (this.#text.charAt(this.#at) === '}') {
      this.#at++
      return keys
    }
    for (;;) {
      const key = this.#string()
      this.#expect(':')
      const [first, ...rest] = path
      this.#space()
      if (first === undefined) {
        this.#skip()
        keys.push(key)
      } else if (key === first && this.#text.charAt(this.#at) === '{') keys = this.#object(rest)
      else if (key === first) throw new SyntaxError('expected an object')
      else this.#skip()
      this.#space()
      if (this.#text.charAt(this.#at) === '}') break
      this.#expect(',')
    }
    this.#at++
    return keys
  }

  /** The keys, in order, of `compilerOptions.paths`. */
  paths(): string[] {
    this.#space()
    if (this.#text.charAt(this.#at) !== '{') throw new SyntaxError('expected an object')
    return this.#object(['compilerOptions', 'paths'])
  }
}

/**
 * The patterns of the tsconfig `json`'s `compilerOptions.paths` in the order written, which TypeScript breaks ties
 * between equally specific patterns by: empty when it has none or they can't be read.
 */
export function pathOrder(json: string): string[] {
  try {
    return new Keys(json).paths()
  } catch {
    return []
  }
}
