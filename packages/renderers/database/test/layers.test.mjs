import {test} from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync, readdirSync} from 'node:fs'
import {createRequire} from 'node:module'
import {dirname, join} from 'node:path'
import {fileURLToPath} from 'node:url'

// The kit's declared layers (`--pk-layer-*`, generated from its ordered lists in src/layers.ts).
const kit = dirname(createRequire(import.meta.url).resolve('@githubnext/projections-renderer-kit/package.json'))
const layers = new Set(
  [...readFileSync(join(kit, 'styles', 'layers.generated.css'), 'utf8').matchAll(/^\s*--pk-layer-([a-z-]+):/gmu)].map(([, name]) => name),
)

test("every z-index in the database renderer's CSS is one of the kit's layers, never a number of its own", () => {
  const source = fileURLToPath(new URL('../src/', import.meta.url))
  const found = []
  for (const name of readdirSync(source).filter(file => file.endsWith('.css'))) {
    readFileSync(join(source, name), 'utf8')
      .split('\n')
      .forEach((line, index) => {
        const value = /\bz-index: ([^;]+);/u.exec(line)?.[1]
        if (value === undefined) return
        const layer = /^var\(--pk-layer-([a-z-]+)\)$/u.exec(value)?.[1]
        if (layer === undefined || !layers.has(layer)) found.push(`${name}:${index + 1}: z-index ${value}`)
      })
  }
  assert.ok(layers.has('under-frame'))
  assert.deepEqual(found, [])
})
