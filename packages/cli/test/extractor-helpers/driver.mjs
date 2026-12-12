// Runs one case of packages/schemas/fixtures/extractor-helpers.json (its JSON is the argument) through
// `@githubnext/projections-sdk/extractor`, as an extractor imports it: the accessors' values, what the methods named in
// `calls` return, what the `checks` return, or the extraction on stdout (after the `checks` and `warnings`), the
// failure report `fail` writes, or
// `error: <message>` on stderr. extractor-helpers.test.mjs runs it with the runner's preload.
import {fail, request, result, warn} from '@githubnext/projections-sdk/extractor'

const testCase = JSON.parse(process.argv[2])
try {
  if (testCase.accessors) {
    process.stdout.write(JSON.stringify(Object.fromEntries(testCase.accessors.map(name => [name, request[name] ?? null]))))
  } else if (testCase.calls) {
    process.stdout.write(JSON.stringify(Object.fromEntries(testCase.calls.map(name => [name, request[name]()]))))
  } else {
    const checked = (testCase.checks ?? []).map(([name, argument]) => request[name](argument))
    for (const warning of testCase.warnings ?? []) warn(warning)
    if (testCase.fail) fail(...testCase.fail)
    if (testCase.result) result(testCase.result)
    else process.stdout.write(JSON.stringify(checked))
  }
} catch (error) {
  process.stderr.write(`error: ${error.message}\n`)
  process.exitCode = 1
}
