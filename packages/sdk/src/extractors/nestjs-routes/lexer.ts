// A TypeScript tokenizer, enough to find decorators, classes and calls without the TypeScript compiler: it skips
// comments, and reads strings, template literals (with their substitutions) and regular expression literals as one
// token each, so a `@Get(` inside any of them is never read as a decorator. A template literal's substitutions are read
// as code (their regular expressions included) and discarded; `template` reads one literal's parts again when a path is
// built from it. Each opening bracket records where its closing one is, so the scanner never searches for it, and
// nesting deeper than `MAX_NESTING` is an error rather than a stack overflow. It reads characters (Unicode scalar
// values), not UTF-16 code units.
import {LONGEST_OPERATOR, MAX_NESTING} from './constants.ts'
import {regex, string, template as templateLiteral, TokenizeError, type Reader, type Template} from './lexer/literals.ts'

export {TokenizeError} from './lexer/literals.ts'
export type {Template} from './lexer/literals.ts'

/** What a token is: an identifier or keyword (`#private` names included), a `'…'` or `"…"` string, a `` `…` `` template literal, a number, a `/…/flags` regular expression literal, or punctuation. */
export type Kind = 'ident' | 'str' | 'template' | 'number' | 'regex' | 'punct'

/** One token of a source file. */
export interface Token {
  readonly kind: Kind
  /** Its text, as written. */
  readonly text: string
  /** A string's value, or a template literal's when it has no substitutions. */
  readonly value: string | undefined
  /** The line it starts on, from 1. */
  readonly line: number
  /** Whether whitespace or a comment comes before it. */
  readonly spaced: boolean
  /**
   * For an opening bracket (`(`, `[` or `{`), how many tokens after it the bracket that closes it is; `undefined` when
   * nothing closes it.
   */
  closer: number | undefined
}

/** Whether `token` is the punctuation `text`. */
export function is(token: Token | undefined, text: string): boolean {
  return token !== undefined && token.kind === 'punct' && token.text === text
}

/** Whether `token` is the identifier or keyword `text`. */
export function isWord(token: Token | undefined, text: string): boolean {
  return token !== undefined && token.kind === 'ident' && token.text === text
}

/** Operators read as one token, longest first. */
const OPERATORS = ['...', '===', '!==', '=>', '?.', '++', '--', '&&', '||', '??', '==', '!=', '<=', '>=', '**', '::']

/** Keywords after which a `/` starts a regular expression rather than a division. */
const BEFORE_EXPRESSION = new Set([
  'return',
  'typeof',
  'instanceof',
  'in',
  'of',
  'new',
  'delete',
  'void',
  'throw',
  'case',
  'do',
  'else',
  'yield',
  'await',
])

/** Keywords whose parenthesized head a statement follows, so a `/` after its `)` starts a regular expression. */
const CONTROL = ['if', 'while', 'for', 'with']

const ALPHABETIC = /^\p{Alphabetic}$/u
const ALPHANUMERIC = /^[\p{Alphabetic}\p{N}]$/u
const WHITE_SPACE = /^\p{White_Space}$/u
const ASCII_DIGIT = /^[0-9]$/u
const ASCII_ALPHANUMERIC = /^[0-9A-Za-z]$/u

/** Whether the character `c` is alphabetic, as Unicode's Alphabetic property says. */
export const alphabetic = (c: string | undefined): boolean => c !== undefined && ALPHABETIC.test(c)
/** Whether the character `c` is alphabetic or numeric. */
export const alphanumeric = (c: string | undefined): boolean => c !== undefined && ALPHANUMERIC.test(c)
/** Whether the character `c` is white space, as Unicode's White_Space property says. */
export const whiteSpace = (c: string | undefined): boolean => c !== undefined && WHITE_SPACE.test(c)

const identStart = (c: string | undefined): boolean => c === '_' || c === '$' || alphabetic(c)
const identPart = (c: string | undefined): boolean => identStart(c) || alphanumeric(c) || c === '\u200c' || c === '\u200d'

class Lexer implements Reader {
  readonly chars: string[]
  at = 0
  line = 1
  tokens: Token[] = []
  spaced = false
  /** The brackets open in `tokens`: each one's index, and whether it opens a control statement's head. */
  open: [number, boolean][] = []
  /** Whether the last token is the `)` that closes a control statement's head. */
  control = false
  /** How deep the enclosing template substitutions and their brackets nest. */
  outer = 0
  /**
   * Where a regular expression's body read from each position, in or out of a `[…]` class, closes (or that it
   * doesn't): each position is read at most twice however many `/` try to start one, so scanning stays linear.
   */
  closes: Int32Array | undefined
  /** The parts of the outermost template literal, when `template` reads one. */
  parts: Template | undefined

  constructor(source: string, parts?: Template) {
    this.chars = Array.from(source)
    this.parts = parts
  }

  peek(ahead: number): string | undefined {
    return this.chars[this.at + ahead]
  }

  skipShebang(): void {
    if (this.peek(0) === '#' && this.peek(1) === '!') {
      while (this.peek(0) !== undefined && this.peek(0) !== '\n') this.at++
    }
  }

  /** Reads tokens to the end, or, for a substitution (`substitution`), past the `}` that closes it. */
  run(substitution: boolean): void {
    const line = this.line
    for (let c = this.peek(0); c !== undefined; c = this.peek(0)) {
      if (this.skipSpace(c)) continue
      if (substitution && c === '}' && !this.open.length) {
        this.at++
        return
      }
      const start = this.at
      const tokenLine = this.line
      const spaced = this.spaced
      this.spaced = false
      const [kind, value] = this.token(c)
      const text = this.chars.slice(start, this.at).join('')
      this.push({kind, text, value, line: tokenLine, spaced, closer: undefined})
    }
    if (substitution) throw new TokenizeError(`line ${line}: a template literal's substitution never ends`)
  }

  /** Adds `token`, matching brackets as they close. */
  push(token: Token): void {
    const index = this.tokens.length
    this.control = false
    if (token.kind === 'punct') {
      if (token.text === '(' || token.text === '[' || token.text === '{') {
        if (this.outer + this.open.length >= MAX_NESTING) {
          throw new TokenizeError(`line ${token.line}: brackets nest deeper than ${MAX_NESTING}`)
        }
        const control = token.text === '(' && this.controlHead()
        this.open.push([index, control])
      } else if (token.text === ')' || token.text === ']' || token.text === '}') {
        const opened = this.open.pop()
        if (opened) {
          const [opener, control] = opened
          this.tokens[opener]!.closer = index - opener
          this.control = control && token.text === ')'
        }
      }
    }
    this.tokens.push(token)
  }

  /** Whether a `(` here opens a control statement's head: the last token is `if`, `while`, `for` or `with`, and not a member's name. */
  controlHead(): boolean {
    const last = this.tokens.at(-1)
    const keyword = CONTROL.some(word => isWord(last, word))
    return keyword && !this.property(1)
  }

  /** Reads a template literal's `${…}` substitution, past the `}` that closes it, as code of its own whose tokens are discarded. */
  substitution(): void {
    const depth = this.outer + this.open.length + 1
    if (depth >= MAX_NESTING) throw new TokenizeError(`line ${this.line}: template literals nest deeper than ${MAX_NESTING}`)
    const {tokens, open, control, spaced, outer} = this
    this.tokens = []
    this.open = []
    this.control = false
    this.spaced = false
    this.outer = depth
    try {
      this.run(true)
    } finally {
      this.tokens = tokens
      this.open = open
      this.control = control
      this.spaced = spaced
      this.outer = outer
    }
  }

  /** Skips the whitespace or comment at `c`, if it is one. */
  skipSpace(c: string): boolean {
    const next = this.peek(1)
    let skipped = true
    if (c === '\n') {
      this.line++
      this.at++
    } else if (whiteSpace(c) || c === '\ufeff') this.at++
    else if (c === '/' && next === '/') this.skipLineComment()
    else if (c === '/' && next === '*') this.skipBlockComment()
    else skipped = false
    this.spaced ||= skipped
    return skipped
  }

  skipLineComment(): void {
    while (this.peek(0) !== undefined && this.peek(0) !== '\n') this.at++
  }

  skipBlockComment(): void {
    const line = this.line
    this.at += 2
    for (;;) {
      const c = this.peek(0)
      if (c === undefined) throw new TokenizeError(`line ${line}: a comment never ends`)
      else if (c === '*' && this.peek(1) === '/') {
        this.at += 2
        return
      } else if (c === '\n') this.line++
      this.at++
    }
  }

  /** Reads the token that starts with `c`: its kind, and its value when it is a string. */
  token(c: string): [Kind, string | undefined] {
    const next = this.peek(1)
    if (c === "'" || c === '"') return ['str', string(this, c)]
    else if (c === '`') return ['template', templateLiteral(this).value]
    else if (c === '/' && this.regexAllowed() && regex(this)) return ['regex', undefined]
    else if (ASCII_DIGIT.test(c) || (c === '.' && next !== undefined && ASCII_DIGIT.test(next))) {
      this.number()
      return ['number', undefined]
    } else if (identStart(c) || (c === '#' && identStart(next))) {
      this.at++
      while (identPart(this.peek(0))) this.at++
      return ['ident', undefined]
    } else {
      this.punct()
      return ['punct', undefined]
    }
  }

  /**
   * Whether a `/` here starts a regular expression: at the start, after an operator or opening bracket, or after a
   * keyword that an expression follows; not after a value, a closing bracket or `++` and `--`.
   */
  regexAllowed(): boolean {
    const last = this.tokens.at(-1)
    if (!last) return true
    else if (last.kind === 'punct' && last.text === ')') return this.control
    else if (last.kind === 'punct') return ![')', ']', '}', '++', '--'].includes(last.text)
    else if (last.kind === 'ident') return BEFORE_EXPRESSION.has(last.text) && !this.property(1)
    else return false
  }

  /** Whether the token `back` from the end is a property's name (`obj.return`, `obj?.if`), which is never a keyword. */
  property(back: number): boolean {
    const index = this.tokens.length - (back + 1)
    const before = index >= 0 ? this.tokens[index] : undefined
    return is(before, '.') || is(before, '?.')
  }

  number(): void {
    for (let c = this.peek(0); c !== undefined; c = this.peek(0)) {
      const previous = this.at > 0 ? this.chars[this.at - 1] : undefined
      const exponentSign = (c === '+' || c === '-') && (previous === 'e' || previous === 'E')
      if (!(ASCII_ALPHANUMERIC.test(c) || c === '_' || c === '.' || exponentSign)) break
      this.at++
    }
  }

  punct(): void {
    const rest = this.chars.slice(this.at, this.at + LONGEST_OPERATOR).join('')
    const operator = OPERATORS.find(candidate => rest.startsWith(candidate))
    this.at += operator === undefined ? 1 : operator.length
  }

}

/**
 * The tokens of `source`; a `TokenizeError` names the line of a string, template literal or comment that never ends, or
 * of brackets and substitutions nested deeper than `MAX_NESTING`.
 */
export function tokenize(source: string): Token[] {
  const lexer = new Lexer(source)
  lexer.skipShebang()
  lexer.run(false)
  return lexer.tokens
}

/** The parts of the template literal `text` is (a template token's text), or `undefined` when it is something else. */
export function template(text: string): Template | undefined {
  const lexer = new Lexer(text, {texts: [], substitutions: []})
  if (lexer.peek(0) !== '`') return undefined
  try {
    templateLiteral(lexer)
  } catch {
    return undefined
  }
  if (lexer.at !== lexer.chars.length) return undefined
  return lexer.parts
}
