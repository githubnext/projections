// The third check of a decomposed built-in (see ../check-built-ins.mjs): its conformance test is a test that runs the
// default composition through the library, as an extension would. The composition must be used in code a test case
// runs (a test case, or a function of the file that one calls, transitively), named through the library's import (an
// alias or a namespace included): a mention in a comment, a string, an unused helper or a same-named local is not one.
// The language's adapter (languages/) reads the test; a file no adapter reads is read as TypeScript.
import {adapterOfFile, librariesOf} from './languages/index.mjs'
import {typescript} from './languages/typescript.mjs'

/** Whether the conformance test is a test, and whether its test cases use the composition through the library. */
export function conformanceEvidence(repo, file, source, declaration) {
  const adapter = adapterOfFile(file) ?? typescript
  return adapter.conformanceEvidence(repo, file, source, librariesOf(repo, declaration, adapter), declaration.composition)
}
