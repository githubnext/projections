#!/usr/bin/env node
// Built-ins: every built-in renderer package, the extractors it draws by default and each kind an extractor's golden
// outputs hold, with the noun the renderer declares for it, as one api/v0 extraction. Rows, in ID order:
//
//   <renderer>                               one per renderer package: what it handles and how many nouns it declares
//   <renderer>/<extractor>                   one per catalog extractor: its golden outputs and the kinds they hold
//   <renderer>/<extractor>/<collection>:<kind>  one per kind a golden output holds: the renderer's declared entry
//
// Everything is read from source (sources.mjs), never by running anything, so any revision extracts, built or not.
// The kinds are what the extractor's tests check it emits; the nouns are the renderer's declared data (`nouns` in its
// rendererConfig, written into renderer.json). rules.yaml holds the rules this extraction is judged by.
import {readdirSync, readFileSync} from 'node:fs'
import {createRequire} from 'node:module'
import path from 'node:path'
import {request, result} from '@githubnext/projections-sdk/extractor'
import {builtIns} from './sources.mjs'
import {extraction} from './rows.mjs'

const repo = request.root
// The TypeScript compiler and a YAML parser, from the dependencies installed in the checkout: the extractor's folder
// holds no packages of its own.
const installed = createRequire(path.join(request.checkout ?? repo, 'package.json'))
const ts = installed('typescript')
const {parse: parseYaml} = installed('yaml')
const read = file => {
  try {
    return readFileSync(path.join(repo, file), 'utf8')
  } catch (error) {
    if (error.code === 'ENOENT' || error.code === 'ENOTDIR' || error.code === 'EISDIR') return undefined
    throw error
  }
}
/** Directories never read: dependencies and build output, which no revision's sources hold. */
const skipped = new Set(['node_modules', 'dist', 'target', '.git'])
const list = directory => {
  const files = []
  const walk = relative => {
    let entries
    try {
      entries = readdirSync(path.join(repo, relative), {withFileTypes: true})
    } catch (error) {
      if (error.code === 'ENOENT' || error.code === 'ENOTDIR') return
      throw error
    }
    for (const entry of entries) {
      const child = `${relative}/${entry.name}`
      if (entry.isDirectory() && !skipped.has(entry.name)) walk(child)
      else if (entry.isFile()) files.push(child)
    }
  }
  walk(directory)
  return files.toSorted()
}

result({schema: 'api/v0', ...extraction(builtIns({read, list, parseYaml, ts}))})
