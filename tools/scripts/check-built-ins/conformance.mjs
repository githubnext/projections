// The third check of a decomposed built-in (see ../check-built-ins.mjs): its conformance test is a test that runs the
// default composition through the library, as an extension would. The composition must be used in code a test case
// runs (a test case, or a function of the file that one calls, transitively), named through the library's import (an
// alias or a namespace included): a mention in a comment, a string, an unused helper or a same-named local is not one.
import {goCode, goImportNames, goPackage, rustCode} from './sources.mjs'
import {goImportPath, languages, libraryKind} from './library.mjs'
import {importedPath, liveCode, nodesOf, scriptProgram, ts} from '../test-evidence.mjs'

const escape = text => text.replaceAll(/[.*+?^${}()|[\]\\]/gu, '\\$&')

/** The index just past the bracket that closes the one at `open`, counting (), [] and {}. */
function closing(code, open) {
  let depth = 0
  for (let at = open; at < code.length; at++) {
    if ('([{'.includes(code[at])) depth++
    else if (')]}'.includes(code[at]) && --depth === 0) return at + 1
  }
  return code.length
}

/** The body of the function whose signature starts at `from`: from its first `{` outside brackets to its match. */
function bodyAfter(code, from) {
  for (let at = from; at < code.length; at++) {
    if (code[at] === '{') return code.slice(at, closing(code, at))
    if ('(['.includes(code[at])) at = closing(code, at) - 1
    if (code[at] === ';') return ''
  }
  return ''
}

/** The functions `roots` reach: each root, and each function a reached body refers to, transitively. */
function reachable(functions, roots, refers) {
  const live = new Set(roots)
  const queue = [...roots]
  while (queue.length) {
    const body = queue.pop().body
    for (const other of functions) {
      if (live.has(other) || !refers(body, other.name)) continue
      live.add(other)
      queue.push(other)
    }
  }
  return [...live]
}

const bare = name => new RegExp(`(?<![.:\\w])${escape(name)}(?!\\w)`, 'u')

/** Go: the bodies of the Test and Example functions, and of the functions of the file they reach. */
function goLive(code) {
  const functions = [...code.matchAll(/^func\s+(\w+)\s*(?:\[[^\]\n]*\])?\(/gmu)].map(match => ({
    name: match[1],
    body: bodyAfter(code, closing(code, match.index + match[0].length - 1)),
  }))
  const tests = functions.filter(({name}) => /^(?:Test|Example)/u.test(name))
  return {tests, live: reachable(functions, tests, (body, name) => bare(name).test(body))}
}

/** Go: whether live code uses `qualifier.Name` through an import of one of the libraries (`pkg.Name`, or `Name` dot-imported). */
function goUses(repo, source, code, libraries, composition) {
  const [qualifier, name] = composition.includes('.') ? composition.split('.') : [undefined, composition]
  const packages = libraries.map(library => {
    const file = (repo.list(library) ?? []).find(entry => entry.endsWith(languages.go) && !entry.endsWith('_test.go'))
    return {path: goImportPath(repo, library), name: goPackage(repo.read(`${library}/${file}`) ?? '')}
  })
  const named = packages.filter(item => item.name === qualifier)
  const imports = goImportNames(source)
  const patterns = (named.length ? named : packages).flatMap(item =>
    imports
      .filter(found => found.path === item.path)
      .map(found => found.name ?? item.name)
      .map(local => (local === '.' ? bare(name) : new RegExp(`(?<![.\\w])${escape(local)}\\s*\\.\\s*${escape(name)}(?!\\w)`, 'u'))),
  )
  const {tests, live} = goLive(code)
  return {test: tests.length > 0, uses: live.some(({body}) => patterns.some(pattern => pattern.test(body)))}
}

/** Rust: whether a #[test] function, or a function it reaches, uses the composition through the library crate. */
function rustUses(repo, code, libraries, composition) {
  const segments = composition.replace(/\(\)$/u, '').split('::')
  const name = segments.at(-1)
  const functions = [...code.matchAll(/((?:#\[[^\]]*\]\s*)*)(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?fn\s+(\w+)/gu)].map(match => ({
    name: match[2],
    test: /#\[(?:\w+::)*test\]/u.test(match[1]),
    body: bodyAfter(code, match.index + match[0].length),
  }))
  const tests = functions.filter(item => item.test)
  const live = reachable(functions, tests, (body, other) => bare(other).test(body))
  const patterns = libraries.flatMap(library => {
    const crate = (/^name\s*=\s*"([^"]+)"/mu.exec(repo.read(`${library}/Cargo.toml`) ?? '')?.[1] ?? '').replaceAll('-', '_')
    if (!crate) return []
    const aliases = [...code.matchAll(new RegExp(`\\buse\\s+${crate}\\s+as\\s+(\\w+)\\s*;`, 'gu'))].map(([, alias]) => alias)
    const found = [new RegExp(`(?<![:\\w])(?:${[crate, ...aliases].join('|')})(?:\\s*::\\s*\\w+)*\\s*::\\s*${escape(name)}(?!\\w)`, 'u')]
    for (const [, items] of code.matchAll(new RegExp(`\\buse\\s+${crate}\\s*::([^;]*);`, 'gu'))) {
      if (/(?:^|::)\s*\*\s*$/u.test(items)) found.push(bare(name))
      for (const [, alias] of items.matchAll(new RegExp(`(?<![:\\w])${escape(name)}(?:\\s+as\\s+(\\w+))?(?!\\w)`, 'gu'))) {
        found.push(bare(alias ?? name))
      }
    }
    return found
  })
  return {test: tests.length > 0, uses: live.some(({body}) => patterns.some(pattern => pattern.test(body)))}
}

/** TypeScript or JavaScript: whether code a test case runs names the composition through a library's import. */
function scriptUses(file, source, libraries, composition) {
  const path = `/${file}`
  const {checker, sourceFile} = scriptProgram(new Map([[path, source]]))
  const parsed = sourceFile(path)
  const live = liveCode(checker, parsed)
  const wanted = composition.replace(/\(\)$/u, '')
  const uses = nodesOf(parsed, node => ts.isIdentifier(node) || ts.isPropertyAccessExpression(node)).some(node => {
    const found = importedPath(checker, node)
    return found && libraries.includes(found.specifier) && found.path.join('.') === wanted && live.isLive(node)
  })
  return {test: live.any, uses}
}

/** Whether the conformance test is a test, and whether its test cases use the composition through the library. */
export function conformanceEvidence(repo, file, source, declaration) {
  const of = kind => declaration.library.filter(library => libraryKind(repo, library) === kind)
  if (file.endsWith(languages.go)) return goUses(repo, source, goCode(source), of('go'), declaration.composition)
  if (file.endsWith(languages.rust)) return rustUses(repo, rustCode(source), of('rust'), declaration.composition)
  return scriptUses(file, source, of('npm'), declaration.composition)
}
