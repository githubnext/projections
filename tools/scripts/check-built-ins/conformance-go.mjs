// The conformance check (conformance.mjs) for a Go test: the composition, `pkg.Name` through the library's import (its
// own name, an alias or a dot import), in a Test function or a runnable Example, or a function of the file they call.
import {bare, closing, escape, functionAt, reachable} from './bodies.mjs'
import {goCode, goImportNames, goPackage} from './go.mjs'
import {goImportPath, languages} from './library.mjs'

/** The Example functions `go test` runs: those with an output comment. Without one, an example is only compiled. */
function runnableExamples(source) {
  const names = new Set()
  for (const match of source.matchAll(/^func\s+(Example(?![a-z])\w*)\s*\(/gmu)) {
    const end = source.indexOf('\n}', match.index)
    if (/^\s*\/\/\s*(?:Unordered output|Output):/mu.test(source.slice(match.index, end < 0 ? source.length : end))) {
      names.add(match[1])
    }
  }
  return names
}

/** Whether a function declares `name` itself (a parameter, `:=`, `var` or `const`), shadowing an import of that name. */
function shadows(text, name) {
  const at = escape(name)
  return [
    new RegExp(`(?<![.\\w])${at}(?:\\s*,\\s*\\w+)*\\s*:=`, 'u'),
    new RegExp(`(?<![.\\w])\\w+(?:\\s*,\\s*\\w+)*\\s*,\\s*${at}\\s*:=`, 'u'),
    new RegExp(`\\b(?:var|const)\\s+${at}(?!\\w)`, 'u'),
    new RegExp(`[(,]\\s*${at}(?:\\s*,\\s*\\w+)*\\s+[\\w*[]`, 'u'),
  ].some(pattern => pattern.test(text))
}

/** Whether a Test function or a runnable Example, or a function of the file one calls, uses the composition. */
export function goUses(repo, source, libraries, composition) {
  const code = goCode(source)
  const [qualifier, name] = composition.includes('.') ? composition.split('.') : [undefined, composition]
  const packages = libraries.map(library => {
    const file = (repo.list(library) ?? []).find(entry => entry.endsWith(languages.go) && !entry.endsWith('_test.go'))
    return {path: goImportPath(repo, library), name: goPackage(repo.read(`${library}/${file}`) ?? '')}
  })
  const named = packages.filter(item => item.name === qualifier)
  const imports = goImportNames(source)
  const locals = (named.length ? named : packages).flatMap(item =>
    imports.filter(found => found.path === item.path).map(found => found.name ?? item.name),
  )
  const examples = runnableExamples(source)
  const functions = [...code.matchAll(/^func\s+(\w+)\s*(?:\[[^\]\n]*\])?\(/gmu)].map(match =>
    functionAt(code, match, match[1], closing(code, match.index + match[0].length - 1)),
  )
  // As go test: Test, or Test followed by anything but a lower-case letter (TestExtend, not Testify).
  const tests = functions.filter(({name: test}) => /^Test(?![a-z])/u.test(test) || examples.has(test))
  const uses = (body, text, local) => {
    if (local === '.') return bare(name).test(body) && !shadows(text, name)
    const pattern = new RegExp(`(?<![.\\w])${escape(local)}\\s*\\.\\s*${escape(name)}(?!\\w)`, 'u')
    return pattern.test(body) && !shadows(text, local)
  }
  const live = reachable(functions, tests, shadows)
  return {test: tests.length > 0, uses: live.some(({body, text}) => locals.some(local => uses(body, text, local)))}
}
