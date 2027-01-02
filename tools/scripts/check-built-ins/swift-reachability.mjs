// The Swift conformance check follows helpers in the same file. A type and its extensions share members,
// but only the type declaration shadows an import. The input has comments and literals blanked out.
import {closing} from './bodies.mjs'
import {swiftFunctions, swiftShadows, swiftTestCases} from './swift-code.mjs'

/** Search from the innermost scope out, including each component of a qualified extension. */
function lookup(from, name, declarations) {
  for (let path = from; ; path = path.slice(0, path.lastIndexOf('.'))) {
    const candidate = `${path}.${name}`
    if (declarations.has(candidate)) return candidate
    if (!path) return undefined
  }
}

/** The enclosing scopes of a declaration or call. Named types share a path with their extensions. */
function swiftScopes(code) {
  const root = {path: '', start: 0, end: code.length}
  const scopes = [root]
  const types = new Set()
  const bases = new Map()
  let scope = root
  const tokens = /\b(struct|class|enum|actor|protocol|extension)\s+(?!(?:func|var|subscript)\b)(\w+(?:\.\w+)*)\b([^{}]*)\{|[{}]/gu
  for (const match of code.matchAll(tokens)) {
    const [token, kind, name, header] = match
    if (token === '}') {
      scope.end = match.index
      scope = scope.parent ?? root
    } else {
      const path = `${scope.path}.${name ?? match.index}`
      if (kind && kind !== 'extension') types.add(path)
      const inherited = /^\s*:\s*([\w.]+(?:\s*,\s*[\w.]+)*)/u.exec(header ?? '')?.[1]
      if (inherited) bases.set(path, [...(bases.get(path) ?? []), ...inherited.split(/\s*,\s*/u)])
      scope = {parent: scope, path, start: match.index, end: code.length}
      scopes.push(scope)
    }
  }
  const at = index => (scopes.findLast(entry => entry.start <= index && index < entry.end) ?? root).path
  return {at, types, bases}
}

/** Count only commas outside nested calls, tuples, closures and collections. */
function arity(text) {
  const open = text.indexOf('(')
  const end = closing(text, open) - 1
  let count = 0
  for (let at = open + 1; at < end; at++) {
    if ('([{'.includes(text[at])) at = closing(text, at) - 1
    else if (text[at] === ',') count++
  }
  const args = text.slice(open + 1, end).trim()
  return args && !args.endsWith(',') ? count + 1 : count
}

/** A function reference has no argument list. Prefer exact arity for overloaded calls. */
function overloads(targets, suffix) {
  if (targets.length < 2 || !/^\s*\(/u.test(suffix)) return targets
  const count = arity(suffix)
  const exact = targets.filter(fn => arity(fn.text.slice(fn.text.search(/\bfunc\s+/u))) === count)
  if (exact.length) return exact
  return targets
}

/** Prefer a member of the type itself over a default supplied by a protocol extension. */
function methods(owner, member, helpers, {types, bases}) {
  const direct = helpers.get(`${owner}.${member}`)
  if (direct) return direct
  const inherited = (bases.get(owner) ?? []).flatMap(base => {
    const path = lookup(owner, base, types) ?? `.${base}`
    return helpers.get(`${path}.${member}`) ?? []
  })
  if (inherited.length) return inherited
  return undefined
}

/** Follow a qualified reference only to methods on that type, not to a same-named free function. */
export function swiftReachable(code) {
  const scopes = swiftScopes(code)
  const functions = swiftFunctions(code)
  const helpers = Map.groupBy(functions, fn => `${scopes.at(fn.start)}.${fn.name}`)
  const live = new Set(swiftTestCases(functions))
  const bodies = []
  const references = /(?<![\w.])(?:(\w+(?:\s*\.\s*\w+)*)\s*\.\s*)?([a-z_]\w*)\b/gu
  for (const fn of live) {
    const start = fn.start + fn.text.length - fn.body.length
    const body = fn.body.replaceAll(references, (call, qualifier, member, offset) => {
      const scope = scopes.at(start + offset)
      const type = qualifier?.replaceAll(/\s/gu, '')
      const local = type && lookup(scope, type, scopes.types)
      const owner = type === 'self' || type === 'Self' ? scopes.at(fn.start) : (local ?? `.${type}`)
      const targets = type ? methods(owner, member, helpers, scopes) : helpers.get(lookup(scope, member, helpers))
      if (!local && !targets) return call
      if (swiftShadows(fn.text, type?.split('.')[0] ?? member)) return call
      if (targets) for (const target of overloads(targets, fn.body.slice(offset + call.length))) live.add(target)
      // Only references left qualified can be evidence of the imported composition.
      return ' '.repeat(call.length)
    })
    bodies.push({...fn, body})
  }
  return bodies
}
