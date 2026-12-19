#!/usr/bin/env node
// Writes the invariants list in .decisions/README.md (its `generated: invariants` region) from the `kind: invariant`
// decision records beside it, so the records are the one source. `tools check --only decisions` fails when it is stale.
//
//   node tools/scripts/decisions.mjs           write it
//   node tools/scripts/decisions.mjs --check   fail if it differs from what the records give
import {readFileSync, writeFileSync} from 'node:fs'
import {join} from 'node:path'
import {fileURLToPath} from 'node:url'
import {decisionsDirectory} from '../cli/src/lib/decision-format.ts'
import {loadSource} from '../cli/src/lib/decision-records.ts'
import {invariantsList, invariantsRegion, withRegion} from '../cli/src/lib/decisions.ts'
import {formatMarkdown} from './reference-docs/shared.mjs'

const root = fileURLToPath(new URL('../../', import.meta.url))
const check = process.argv.includes('--check')
const loaded = loadSource({root, directory: decisionsDirectory})
if (loaded.problems.length) {
  for (const problem of loaded.problems) console.error(`${problem.file}:${problem.line ?? 1}: ${problem.message}`)
  process.exit(1)
}
const path = join(root, invariantsRegion.file)
const current = readFileSync(path, 'utf8')
const replaced = withRegion(current, invariantsList(loaded.decisions))
if (replaced === undefined) {
  console.error(`${invariantsRegion.file} has no "<!-- generated: ${invariantsRegion.name} -->" region`)
  process.exit(1)
}
// Named without its leading dot: path.matchesGlob skips dot directories, so `**/*.md`'s Markdown options wouldn't apply.
const next = await formatMarkdown(invariantsRegion.file.replace(/^\./u, ''), replaced)
if (check) {
  if (next !== current) {
    console.error(`${invariantsRegion.file}: the invariants list is stale; run node tools/scripts/decisions.mjs`)
    process.exit(1)
  }
} else if (next !== current) {
  writeFileSync(path, next)
  console.log(`wrote ${invariantsRegion.file}`)
}
