// The runner's scope globs as `globset` parses them (packages/cli/src/runtime/scope.rs), for ./scope-glob.ts.

import {characterClass, type Parser, star} from './scope-glob-parts.ts'
import {last, type Token, Unparsed} from './scope-glob-token.ts'

/** `glob`'s tokens, as globset parses them. */
export function parse(glob: string): Token[] {
  const characters = Array.from(glob)
  let index = 0
  let previous: string | undefined
  let current: string | undefined
  const branches: Token[][] = [[]]
  const alternates: number[] = []
  const bump = () => {
    previous = current
    current = characters[index++]
    return current
  }
  const peek = () => characters[index]
  const branch = () => last(branches)
  const push = (token: Token) => branch().push(token)
  const parser: Parser = {bump, peek, previous: () => previous, branch, depth: () => branches.length}
  for (let character = bump(); character !== undefined; character = bump()) {
    if (character === '?') push({kind: 'any'})
    else if (character === '*') star(parser)
    else if (character === '[') push(characterClass(bump, peek))
    else if (character === '{') {
      alternates.push(branches.length)
      branches.push([])
    } else if (character === '}') {
      const start = alternates.pop()
      if (start === undefined) throw new Unparsed()
      push({kind: 'alternates', branches: branches.splice(start)})
    } else if (character === ',' && alternates.length > 0) branches.push([])
    else if (character === '\\') {
      const escaped = bump()
      if (escaped === undefined) throw new Unparsed()
      push({kind: 'literal', character: escaped})
    } else push({kind: 'literal', character})
  }
  if (branches.length > 1) throw new Unparsed()
  return last(branches)
}
