// For error-text-code.mjs: where a script's code is, telling its comments, literals and (in `.jsx` and `.tsx`) JSX text
// from it, a regular expression from a division, and a template's `${…}` and JSX's `{…}` as the code they are.
import {blockEnd, lineEnd, quoted, regexEnd} from './error-text-literals.mjs'

/** What may come before a regular expression literal in a script, rather than a division. */
const beforeRegex = /(?:^|[(,=:[!&|?{};+\-*%<>~^]|\b(?:return|typeof|case|do|else|in|of|void|yield|await))\s*$/u

/** What opens a parenthesis whose close a regular expression may follow: a control-flow condition's. */
const controlFlow = /\b(?:if|while|for|with)\s*$/u
/** The start of a JSX element or fragment, in a `.jsx` or `.tsx` file where an expression may start. */
const jsxStart = /^<[A-Za-z>]/u

/**
 * Whether each index of `source` (a script) is code, as a mask: 1 for code, 0 in a comment, a literal or, in a `.jsx`
 * or `.tsx` file (`jsx`), JSX text.
 */
export function scriptCode(source, jsx) {
  const code = new Uint8Array(source.length)
  new Scanner(source, code, jsx).scan(0, false)
  return code
}

/** Marks the code of a script in `code`, telling a regular expression from a division and JSX from a comparison. */
class Scanner {
  constructor(source, code, jsx) {
    Object.assign(this, {source, code, jsx})
  }

  /**
   * Marks the code from `start` until the source's end or, inside a template's `${…}` or JSX's `{…}` (`inside`), the
   * brace that closes it; the index after.
   */
  scan(start, inside) {
    const {source, code} = this
    let depth = 0
    let index = start
    /** Whether each open parenthesis is a control-flow condition's, and whether the last code closed one. */
    const parentheses = []
    let afterCondition = false
    while (index < source.length) {
      const character = source[index]
      const pair = source.slice(index, index + 2)
      const before = source.slice(Math.max(0, index - 12), index)
      const expression = beforeRegex.test(before) || afterCondition
      if (pair === '//') index = lineEnd(source, index)
      else if (pair === '/*') index = blockEnd(source, index)
      else if (character === '"' || character === "'") index = quoted(source, index, code)
      else if (character === '`') index = this.template(index)
      else if (character === '/' && expression) index = regexEnd(source, index)
      else if (this.jsx && expression && jsxStart.test(source.slice(index, index + 2))) index = this.element(index)
      else if (character === '}' && inside && depth === 0) return index + 1
      else {
        if (character === '{') depth += 1
        else if (character === '}') depth -= 1
        else if (character === '(') parentheses.push(controlFlow.test(before))
        if (!/\s/u.test(character)) afterCondition = character === ')' && parentheses.pop() === true
        code[index] = 1
        index += 1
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
