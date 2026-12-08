import {test} from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {createElement} from 'react'
import {renderToStaticMarkup} from 'react-dom/server'
import {toneAttributes} from '../dist/index.js'
import {DataTable, Text} from '../dist/react.js'

test('a tone is an attribute, and the default tone adds none', () => {
  assert.deepEqual(toneAttributes('quiet'), {'data-projections-tone': 'quiet'})
  assert.deepEqual(toneAttributes('flag'), {'data-projections-tone': 'flag'})
  assert.deepEqual(toneAttributes('default'), {})
  assert.deepEqual(toneAttributes(undefined), {})
})

test('Text carries its tone, and a flag sets its own weight', () => {
  const text = props => renderToStaticMarkup(createElement(Text, props, 'reads'))
  assert.match(text({tone: 'quiet'}), /^<span class="pk-text" data-projections-tone="quiet" style="font-size:[^"]*;font-weight:/u)
  assert.match(text({tone: 'flag', weight: 'normal'}), /^<span class="pk-text" data-projections-tone="flag" style="font-size:[^;"]*">/u)
  assert.doesNotMatch(text({tone: 'muted'}), /data-projections-tone/u)
  assert.doesNotMatch(text({}), /data-projections-tone/u)
})

test("a table row's cells carry each version's tone, so the reserved width holds when it changes", () => {
  const columns = [{id: 'name', label: 'Name', value: item => item.name}]
  const rows = [
    {id: 'w', before: {name: 'write', flagged: true}, after: {name: 'write', flagged: false}, status: 'unchanged'},
    {id: 'r', before: {name: 'read', quiet: true}, after: {name: 'read', quiet: true}, status: 'unchanged'},
  ]
  const tone = item => (item.flagged ? 'flag' : item.quiet ? 'quiet' : 'default')
  const markup = renderToStaticMarkup(createElement(DataTable, {label: 'Tools', columns, rows, comparing: true, progress: 1, tone}))
  // The row shows After (default), and reserves Before's width in Before's tone.
  assert.match(
    markup,
    // Each value as text that wraps between its words (`BreakableText`).
    /<span class="pk-table-text pk-label"><span class="pk-breakable">write<\/span><\/span><span class="pk-table-reserve-other pk-label" aria-hidden="true"><span data-projections-tone="flag"><span class="pk-breakable">write<\/span><\/span>/u,
  )
  assert.match(
    markup,
    /<span class="pk-table-text pk-label"><span data-projections-tone="quiet"><span class="pk-breakable">read<\/span><\/span><\/span>/u,
  )
  assert.doesNotMatch(markup, /role="row"[^>]*data-projections-tone/u)
})

test('tones stay neutral: no change hue, dash or opacity, and a flag keeps the color it has', () => {
  const css = readFileSync(new URL('../styles/text.css', import.meta.url), 'utf8')
  const rules = [...css.matchAll(/[^{}]*\[data-projections-tone='(?:quiet|flag)'\][^{}]*\{([^}]*)\}/gu)].map(match => match[1])
  assert.equal(rules.length, 3)
  for (const rule of rules) {
    assert.doesNotMatch(rule, /added|removed|modified|moved|pk-region|dash|opacity/u)
    for (const value of rule.matchAll(/: ([^;]+);/gu)) {
      assert.match(value[1], /^var\(--(?:text|muted|projections-font-weight-semibold)\)$/u)
    }
  }
  for (const flag of css.matchAll(/\[data-projections-tone='flag'\][^{}]*\{([^}]*)\}/gu)) assert.doesNotMatch(flag[1], /color|fill/u)
})
