import {test} from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {noticeSections} from '@githubnext/projections-renderer-sdk/notices'

// The third-party notices an exported page carries (`projections show|compare --html|--pr-artifact`).
const text = readFileSync(new URL('../dist/client/export/THIRD_PARTY_NOTICES.txt', import.meta.url), 'utf8')
const groups = text.split(/^===== License text .+ =====$/mu).slice(1)
const listed = new Set(groups.flatMap(group => [...group.matchAll(/^- (.+?)(?:: .+)?$/gmu)].map(match => match[1])))

test("an exported page's notices name every package of the built-in renderers, its script and the Wasm Engine", () => {
  const renderers = readFileSync(new URL('../dist/client/renderers/THIRD_PARTY_NOTICES.txt', import.meta.url), 'utf8')
  for (const heading of noticeSections(renderers).keys()) assert.ok(listed.has(heading.slice(6, -6)), heading)
  const names = new Set([...listed].map(entry => entry.split(' ')[0]))
  for (const name of ['react-dom', 'shadcn/ui', '@exodus/schemasafe', 'serde_jcs', 'Projector']) assert.ok(names.has(name), name)
  // Crates only the native CLI compiles in aren't on the page.
  for (const name of ['tokio', 'clap', 'axum', 'hyper']) assert.ok(!names.has(name), name)
})

test("an exported page's notices print each license text once, after its packages", () => {
  const texts = groups.map(group => group.slice(group.indexOf('\n\n')).replaceAll(/\s+/gu, ' '))
  assert.equal(new Set(texts).size, texts.length)
  assert.match(text, /^- react-dom [\d.]+ \(MIT\): LICENSE\n {2}Copyright \(c\) Meta Platforms, Inc\. and affiliates\.$/mu)
})
