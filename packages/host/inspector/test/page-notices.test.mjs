import {test} from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {noticeSections} from '@githubnext/projections-renderer-sdk/notices'

// The third-party notices an exported page carries: an `--html` page's, and a pull request artifact page's, which has
// no Engine.
const read = file => readFileSync(new URL(`../dist/client/export/${file}`, import.meta.url), 'utf8')
const pages = {html: read('THIRD_PARTY_NOTICES.txt'), artifact: read('THIRD_PARTY_NOTICES.pr-artifact.txt')}
const groups = text => text.split(/^===== License text .+ =====$/mu).slice(1)
const listed = text => new Set(groups(text).flatMap(group => [...group.matchAll(/^- (.+?)(?:: .+)?$/gmu)].map(match => match[1])))
const names = text => new Set([...listed(text)].map(entry => entry.split(' ')[0]))

test("an exported page's notices name every package of the built-in renderers and its script, and the Engine's only when it runs it", () => {
  const renderers = readFileSync(new URL('../dist/client/renderers/THIRD_PARTY_NOTICES.txt', import.meta.url), 'utf8')
  for (const text of Object.values(pages)) {
    for (const heading of noticeSections(renderers).keys()) assert.ok(listed(text).has(heading.slice(6, -6)), heading)
    for (const name of ['react-dom', 'shadcn/ui', 'Projector']) assert.ok(names(text).has(name), name)
    // Crates only the native CLI compiles in are on neither page.
    for (const name of ['tokio', 'clap', 'axum', 'hyper']) assert.ok(!names(text).has(name), name)
  }
  assert.ok(names(pages.html).has('serde_jcs'))
  assert.ok(!names(pages.artifact).has('serde_jcs'))
})

test("an exported page's notices print each license text once, after its packages", () => {
  for (const text of Object.values(pages)) {
    const texts = groups(text).map(group => group.slice(group.indexOf('\n\n')).replaceAll(/\s+/gu, ' '))
    assert.equal(new Set(texts).size, texts.length)
    assert.match(text, /^- react-dom [\d.]+ \(MIT\): LICENSE\n {2}Copyright \(c\) Meta Platforms, Inc\. and affiliates\.$/mu)
  }
})
