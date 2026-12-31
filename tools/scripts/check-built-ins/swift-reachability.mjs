// The Swift conformance check follows helpers in the same file. A type and its extensions share members,
// but only the type declaration shadows an import. The input has comments and literals blanked out.
import {swiftFunctions, swiftShadows, swiftTestCases} from './swift-code.mjs'

/** The enclosing scopes of a declaration or call. Named types share a path with their extensions. */
function swiftScopes(code) {
  const root = {path: '', start: 0, end: code.length}
  const scopes = [root]
  const types = new Set()
  let scope = root
  const tokens = /\b(struct|class|enum|actor|protocol|extension)\s+(\w+)\b(?!\.)[^{}]*\{|[{}]/gu
  for (const match of code.matchAll(tokens)) {
    const [token, kind, name] = match
    if (token === '}') {
      scope.end = match.index
      scope = scope.parent ?? root
    } else {
      const path = `${scope.path}.${name ?? match.index}`
      if (kind && kind !== 'extension') types.add(path)
      scope = {parent: scope, path, start: match.index, end: code.length}
      scopes.push(scope)
    }
  }
  const at = index => scopes.findLast(entry => entry.start <= index && index < entry.end) ?? root
  function lookup(from, name, declarations) {
    for (let outer = from; outer; outer = outer.parent) {
      const path = `${outer.path}.${name}`
      if (declarations.has(path)) return path
    }
    return undefined
  }
  return {at, lookup, types}
}

/** Follow a qualified reference only to methods on that type, not to a same-named free function. */
export function swiftReachable(code) {
  const {at, lookup, types} = swiftScopes(code)
  const functions = swiftFunctions(code)
  const helpers = Map.groupBy(functions, fn => `${at(fn.start).path}.${fn.name}`)
  const live = new Set(swiftTestCases(functions))
  const bodies = []
  for (const fn of live) {
    const start = fn.start + fn.text.length - fn.body.length
    const enclosing = at(fn.start).path
    const body = fn.body.replaceAll(/(?<![\w.])(?:(\w+)\s*\.\s*)?([a-z_]\w*)\b/gu, (call, type, member, offset) => {
      const scope = at(start + offset)
      const local = type && lookup(scope, type, types)
      const owner = type === 'self' || type === 'Self' ? enclosing : (local ?? `.${type}`)
      const targets = helpers.get(type ? `${owner}.${member}` : lookup(scope, member, helpers))
      if (!local && !targets) return call
      if (swiftShadows(fn.text, type ?? member)) return call
      if (targets) for (const target of targets) live.add(target)
      // Only references left qualified can be evidence of the imported composition.
      return ' '.repeat(call.length)
    })
    bodies.push({...fn, body})
  }
  return bodies
}
