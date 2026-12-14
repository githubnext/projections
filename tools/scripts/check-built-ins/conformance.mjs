// The third check of a decomposed built-in (see ../check-built-ins.mjs): its conformance test is a test that runs the
// default composition through the library, as an extension would. The composition must be used in code a test case
// runs (a test case, or a function of the file that one calls, transitively), named through the library's import (an
// alias or a namespace included): a mention in a comment, a string, an unused helper or a same-named local is not one.
import {goUses} from './conformance-go.mjs'
import {rustUses} from './conformance-rust.mjs'
import {languages, libraryKind} from './library.mjs'
import {importedPath, liveCode, nodesOf, scriptProgram, ts} from '../test-evidence.mjs'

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
  // go test runs only the tests in _test.go files.
  if (file.endsWith('_test.go')) return goUses(repo, source, of('go'), declaration.composition)
  if (file.endsWith(languages.go)) return {test: false, uses: false}
  if (file.endsWith(languages.rust)) return rustUses(repo, source, of('rust'), declaration.composition)
  return scriptUses(file, source, of('npm'), declaration.composition)
}
