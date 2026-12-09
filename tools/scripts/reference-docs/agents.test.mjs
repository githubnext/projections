import assert from 'node:assert/strict'
import {readFile} from 'node:fs/promises'
import {join} from 'node:path'
import test from 'node:test'
import {agentText, danglingLeadIns} from './agents.mjs'
import {root} from './shared.mjs'

test('a prompt block stays in the agent text, so the sentence leading into it is complete', () => {
  const page = '# Start\n\nPaste this into your coding agent:\n\n```prompt Copy setup prompt\nExplore this repository.\n```\n\n## Next\n'
  const text = agentText('docs/setup/start.md', page)
  assert.equal(text, 'Paste this into your coding agent:\n\n```text\nExplore this repository.\n```\n\n## Next\n')
  assert.deepEqual(danglingLeadIns(text), [])
})

test('a sentence ending with a colon and followed by nothing is reported', () => {
  assert.deepEqual(danglingLeadIns('Follow the steps below:\n\n## Download\n'), ['1: Follow the steps below:'])
  assert.deepEqual(danglingLeadIns('Intro.\n\nShows the diff before editing anything:\n\nCommit the change.\n'), [
    '3: Shows the diff before editing anything:',
  ])
  assert.deepEqual(danglingLeadIns('Run:\n'), ['1: Run:'])
  for (const follows of ['- an item', '1. a step', '```sh\nrun\n```', '| a | b |', '> quoted', '<img src="x">']) {
    assert.deepEqual(danglingLeadIns(`Then:\n\n${follows}\n`), [], follows)
  }
  assert.deepEqual(danglingLeadIns('A line that wraps:\nand continues.\n'), [])
  assert.deepEqual(danglingLeadIns('```yaml\nkey:\n\nother: 1\n```\n'), [])
})

/** The `enum` of the first `signal` property anywhere in `schema`. */
const signalEnum = schema =>
  Array.isArray(schema?.properties?.signal?.enum)
    ? schema.properties.signal.enum
    : typeof schema === 'object' && schema !== null
      ? Object.values(schema).reduce((found, value) => found ?? signalEnum(value), undefined)
      : undefined

test('the setup page lists every signal the sweep gives, best first, and the sweep schemas allow each one', async () => {
  const read = file => readFile(join(root, file), 'utf8')
  // The enum's variants in the order they rank the sweep, each by the name `Signal::name` gives it.
  const source = await read('packages/cli/src/sweep/signal.rs')
  const names = Object.fromEntries([...source.matchAll(/Self::(\w+) => "(\w+)"/gu)].map(match => [match[1], match[2]]))
  const variants = [...(/pub enum Signal \{([^}]*)\}/u.exec(source)?.[1].matchAll(/^\s*(\w+),/gmu) ?? [])].map(match => match[1])
  // A classification the sweep reports as a row's status instead of a signal (`blocked`) is no signal.
  const sweep = JSON.parse(await read('packages/schemas/schemas/cli/sweep/v0.json'))
  const statuses = new Set(sweep.$defs.projectionStatus.enum)
  const sweepSignals = new Set(signalEnum(sweep))
  const signals = variants.map(variant => names[variant]).filter(name => sweepSignals.has(name) || !statuses.has(name))
  assert.ok(signals.length > 0 && signals.every(Boolean), `signal.rs: ${variants.join(', ')}`)
  const page = await read('docs/setup/quick-start.md')
  const list = page.slice(page.indexOf('Each projection gets one of these signals')).split('\n\n')[1] ?? ''
  assert.deepEqual(
    [...list.matchAll(/^- \x60(\w+)\x60:/gmu)].map(match => match[1]),
    signals,
  )
  for (const schema of ['sweep', 'sweep-line']) {
    const allowed = signalEnum(JSON.parse(await read(`packages/schemas/schemas/cli/${schema}/v0.json`)))
    assert.deepEqual((allowed ?? []).toSorted(), signals.toSorted(), schema)
  }
})
