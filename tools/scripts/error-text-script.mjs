// For error-text-code.mjs: where a script's code is, telling its comments, literals and (in `.jsx` and `.tsx`) JSX text
// from it, a regular expression from a division, and a template's `${…}` and JSX's `{…}` as the code they are.
import {blockEnd, lineEnd, opensObject, quoted, regexEnd, startsExpression, wordAt} from './error-text-literals.mjs'

/** The keywords whose parenthesized condition a statement, and so a regular expression, may follow. */
const controlFlow = new Set(['if', 'while', 'for', 'with'])
/** The start of a JSX element or fragment, in a `.jsx` or `.tsx` file where an expression may start. */
const jsxStart = /^<[A-Za-z>]/u
/** A TypeScript generic arrow function's type parameters in a `.tsx` file (`<T,>`, `<T extends U>`), which aren't JSX. */
const typeParameters = /^<[A-Za-z_$][\w$]*\s*(?:,|extends\b)/u

/**
 * Whether each index of `source` (a script) is code, as masks: `code` 1 for code, 0 in a comment, a literal or, in a
 * `.jsx` or `.tsx` file (`jsx`), JSX text; `comments` 1 in a comment.
 */
export function scriptCode(source, jsx) {
  const code = new Uint8Array(source.length)
  const comments = new Uint8Array(source.length)
  new Scanner(source, code, comments, jsx).scan(0, false)
  return {code, comments}
}

/** Marks the code of a script in `code`, telling a regular expression from a division and JSX from a comparison. */
class Scanner {
  constructor(source, code, comments, jsx) {
    Object.assign(this, {source, code, comments, jsx})
  }

  /** Skips the comment at `index` to `end`, marking it a comment; the index after. */
  comment(index, end) {
    this.comments.fill(1, index, end)
    return end
  }

  /**
   * Marks the code from `start` until the source's end or, inside a template's `${…}` or JSX's `{…}` (`inside`), the
   * brace that closes it; the index after.
   */
  scan(start, inside) {
    const {source, code} = this
    let depth = 0
    let index = start
    /**
     * Whether each open parenthesis is a control-flow condition's and each open brace an object literal's; whether the
     * last code ended a statement (a condition's `)`, a block's `}`), and where it is.
     */
    const parentheses = []
    const braces = []
    let statementEnded = false
    let last = -1
    while (index < source.length) {
      const character = source[index]
      const pair = source.slice(index, index + 2)
      const expression = startsExpression(source, last, statementEnded)
      const element = this.jsx && expression && jsxStart.test(pair) && !typeParameters.test(source.slice(index, index + 80))
      if (pair === '//') index = this.comment(index, lineEnd(source, index))
      else if (pair === '/*') index = this.comment(index, blockEnd(source, index))
      else if (character === '"' || character === "'") index = quoted(source, index, code)
      else if (character === '`') index = this.template(index)
      else if (character === '/' && expression) index = regexEnd(source, index)
      else if (element) index = this.element(index)
      else if (character === '}' && inside && depth === 0) return index + 1
      else {
        if (character === '{') {
          depth += 1
          braces.push(opensObject(source, last))
        } else if (character === '}') depth -= 1
        else if (character === '(') parentheses.push(last >= 0 && controlFlow.has(wordAt(source, last)))
        if (!/\s/u.test(character)) {
          statementEnded = (character === ')' && parentheses.pop() === true) || (character === '}' && braces.pop() === false)
          last = index
        }
        code[index] = 1
        index += 1
      }
      // A literal, regular expression or element is an operand: what follows it doesn't start an expression.
      if (index > 0 && !code[index - 1] && !this.comments[index - 1] && !/\s/u.test(source[index - 1] ?? '')) {
        statementEnded = false
        last = index - 1
      }
    }
    return index
  }

  /** The index after the template literal starting at `index`, its `${…}` marked as the code they are. */
  template(index) {
    const {source, code} = this
    code[index] = 1
    let at = index + 1
    while (at < source.length && source[at] !== '`') {
      if (source[at] === '\\') at += 2
      else if (source.startsWith('${', at)) at = this.scan(at + 2, true)
      else at += 1
    }
    return at + 1
  }

  /** The index after the JSX element or fragment starting at `index`: its text and attributes' literals aren't code. */
  element(index) {
    const {source} = this
    let at = this.tag(index)
    if (source[at - 2] === '/') return at
    while (at < source.length && !source.startsWith('</', at)) {
      if (source[at] === '{') at = this.scan(at + 1, true)
      else if (jsxStart.test(source.slice(at, at + 2))) at = this.element(at)
      else at += 1
    }
    const close = source.indexOf('>', at)
    if (close < 0) return source.length
    else return close + 1
  }

  /** The index after the tag opening at `index`, its `{…}` attributes marked as code. */
  tag(index) {
    const {source} = this
    let at = index + 1
    while (at < source.length && source[at] !== '>') {
      if (source[at] === '{') at = this.scan(at + 1, true)
      else if (source[at] === '"' || source[at] === "'") at = quoted(source, at, new Uint8Array(0))
      else at += 1
    }
    return at + 1
  }
}
