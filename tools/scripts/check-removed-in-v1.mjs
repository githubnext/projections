// Checks the "removed in v1" ledger against the published schemas (removed-in-v1.mjs), as `path:line: message`.
// Usage: node tools/scripts/check-removed-in-v1.mjs
import {readFileSync, readdirSync} from 'node:fs'
import {join, relative, sep} from 'node:path'
import {fileURLToPath} from 'node:url'
import {deprecatedPointers, ledgerProblems} from './removed-in-v1.mjs'

const root = fileURLToPath(new URL('../../', import.meta.url))
const schemasDirectory = join(root, 'packages/schemas/schemas')
const ledgerPath = join(root, 'packages/schemas/removed-in-v1.json')
const posix = path => path.split(sep).join('/')

function schemaFiles(directory) {
  const found = []
  for (const entry of readdirSync(directory, {withFileTypes: true})) {
    const path = join(directory, entry.name)
    if (entry.isDirectory()) found.push(...schemaFiles(path))
    else if (entry.name.endsWith('.json')) found.push(path)
  }
  return found
}

const files = {}
const schemas = {}
for (const file of schemaFiles(schemasDirectory)) {
  const id = posix(relative(schemasDirectory, file)).replace(/\.json$/u, '')
  files[id] = file
  schemas[id] = JSON.parse(readFileSync(file, 'utf8'))
}
const ledgerText = readFileSync(ledgerPath, 'utf8')
const ledger = JSON.parse(ledgerText)

// The line of the `occurrence`th (from 0) `needle` in `text`, else the first line.
function lineOf(text, needle, occurrence = 0) {
  let index = -1
  for (let seen = 0; seen <= occurrence; seen += 1) {
    index = needle ? text.indexOf(needle, index + 1) : -1
    if (index < 0) return 1
  }
  return text.slice(0, index).split('\n').length
}

// Entries in either list: a problem with one is reported at the ledger, not at its schema.
const entries = [ledger?.removals, ledger?.removed].flatMap(list => (Array.isArray(list) ? list : []))
const listedIds = new Set(entries.map(entry => `${entry?.schema}#${entry?.pointer}`))
for (const problem of ledgerProblems(schemas, ledger)) {
  const unlisted = problem.schema !== null && problem.schema in files && !listedIds.has(`${problem.schema}#${problem.pointer}`)
  if (unlisted) {
    const text = readFileSync(files[problem.schema], 'utf8')
    // Schemas are parsed in document order, so the nth deprecated node is the nth `"deprecated": true`.
    const occurrence = deprecatedPointers(schemas[problem.schema]).indexOf(problem.pointer)
    console.log(`${posix(relative(root, files[problem.schema]))}:${lineOf(text, '"deprecated": true', occurrence)}: ${problem.message}`)
  } else {
    console.log(`${posix(relative(root, ledgerPath))}:${lineOf(ledgerText, problem.pointer)}: ${problem.message}`)
  }
  process.exitCode = 1
}
