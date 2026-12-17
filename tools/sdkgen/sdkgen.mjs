// Generates what every extractor SDK shares from one source (docs/design/proposals/extractor-sdks.md): the SDK
// contract's constants and shared messages, and the token estimator's weight tables, as modules of the TypeScript, Go,
// Python, Rust and .NET SDKs, and the concept table in the extractor contract. Offline and deterministic, with no
// toolchain: each emitter writes its language formatted. `--check` fails instead when a file differs.
import {readFileSync, writeFileSync} from 'node:fs'
import {dirname, join} from 'node:path'
import {fileURLToPath} from 'node:url'
import {readContract, readWeights} from './contract.mjs'
import {conceptsPath, withConceptTable} from './concepts.mjs'
import {csharp} from './emit/csharp.mjs'
import {go} from './emit/go.mjs'
import {python} from './emit/python.mjs'
import {rust} from './emit/rust.mjs'
import {typescript} from './emit/typescript.mjs'

const repository = join(dirname(fileURLToPath(import.meta.url)), '../..')
const contract = readContract(repository)
const weights = readWeights(repository)

checkTemplates(contract)

/** Every file sdkgen writes, and its text. */
const outputs = Object.entries({
  ...typescript(contract, weights),
  ...python(contract, weights),
  ...go(contract, weights),
  ...rust(contract),
  ...csharp(contract),
}).map(([path, lines]) => [path, lines.join('\n')])
outputs.push([conceptsPath, withConceptTable(readFileSync(join(repository, conceptsPath), 'utf8'), contract)])

const check = process.argv.includes('--check')
const stale = []
for (const [path, text] of outputs) {
  const target = join(repository, path)
  let current
  try {
    current = readFileSync(target, 'utf8')
  } catch {
    current = undefined
  }
  if (current === text) continue
  if (check) stale.push(path)
  else writeFileSync(target, text)
}
if (stale.length) {
  console.error(`Out of date: ${stale.join(', ')}. Run node tools/sdkgen/sdkgen.mjs`)
  process.exitCode = 1
}

/** Each message's `{placeholder}`s are exactly the ones it describes, so every SDK fills each one. */
function checkTemplates({messages}) {
  for (const {name, template, placeholders} of messages) {
    const used = new Set([...template.matchAll(/\{([a-zA-Z]+)\}/gu)].map(match => match[1]))
    const described = new Set(Object.keys(placeholders))
    const differ = [...used].filter(placeholder => !described.has(placeholder))
    const unused = [...described].filter(placeholder => !used.has(placeholder))
    if (differ.length || unused.length) {
      throw new Error(`The message ${name} uses {${differ.join('}, {')}} and describes {${unused.join('}, {')}}: they must be the same`)
    }
  }
}
