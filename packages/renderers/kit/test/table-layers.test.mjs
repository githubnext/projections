import {test} from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync, readdirSync} from 'node:fs'
import {spawnSync} from 'node:child_process'
import {fileURLToPath} from 'node:url'
import {tableLayerDepths, tableLayerLists, tableLinePrecedence, unhonoredOrders} from '../src/table-layers.ts'

const styles = fileURLToPath(new URL('../styles/', import.meta.url))
const tableStyles = readdirSync(styles).filter(name => /^table(?:-(?!layers\.generated).*)?\.css$/u.test(name))

test('each list is ordered top to bottom around its base, and a layer has one name across the lists', () => {
  assert.deepEqual(
    tableLayerDepths(tableLinePrecedence)
      .map(({name, z}) => [name, z])
      .slice(-2),
    [
      ['column-hairline', 1],
      ['row-rule', 0],
    ],
  )
  const names = tableLayerLists.flatMap(list => list.layers.map(layer => layer.name))
  assert.equal(new Set(names).size, names.length)
  for (const list of tableLayerLists) {
    const depths = tableLayerDepths(list).map(({z}) => z)
    assert.deepEqual(
      depths,
      depths.toSorted((a, b) => b - a),
      list.title,
    )
  }
  assert.throws(() => tableLayerDepths({title: 'Broken', base: 'missing', layers: [{name: 'a', why: ''}]}), /isn't one of its layers/u)
})

/**
 * Where these lines meet in a table, the first is drawn on top: the decisions the line precedence makes, written out, so
 * reordering it is a choice made here too. The table lines browser suite checks the drawn table against the list.
 */
const winners = [
  ['frame-top', 'heading-rule'],
  ['ring', 'heading-rule'],
  ['ring', 'change-hue'],
  ['change-hue', 'heading-rule'],
  ['held-change', 'heading-rule'],
  ['heading-rule', 'held-neutral'],
  ['heading-rule', 'row-rule'],
  ['heading-rule', 'column-hairline'],
  ['heading-rule', 'divider'],
  ['heading-rule', 'frame-foot'],
  ['change-hue', 'held-change'],
  ['change-hue', 'held-neutral'],
  ['change-hue', 'frame-foot'],
  ['change-hue', 'row-rule'],
  ['change-hue', 'column-hairline'],
  ['change-hue', 'divider'],
  ['held-change', 'held-neutral'],
  ['held-change', 'frame-foot'],
  ['held-change', 'row-rule'],
  ['held-change', 'column-hairline'],
  ['held-change', 'divider'],
  ['held-neutral', 'frame-foot'],
  ['held-neutral', 'row-rule'],
  ['held-neutral', 'column-hairline'],
  ['held-neutral', 'divider'],
  ['frame-foot', 'row-rule'],
  ['frame-foot', 'column-hairline'],
  ['frame-foot', 'divider'],
  ['divider', 'column-hairline'],
  ['divider', 'row-rule'],
  ['column-hairline', 'row-rule'],
]

test('where two lines meet, the line precedence puts the one decided on top', () => {
  const rank = new Map(tableLayerDepths(tableLinePrecedence).map(({name, z}) => [name, z]))
  const flipped = winners
    .filter(([top, under]) => !((rank.get(top) ?? -Infinity) > (rank.get(under) ?? Infinity)))
    .map(([top, under]) => `${top} over ${under}`)
  assert.deepEqual(flipped, [], 'the list no longer puts these on top: update the list or these decisions')
  // Every pair of lines in the list is decided here, so no reordering goes unremarked.
  const names = tableLinePrecedence.layers.map(layer => layer.name)
  const decided = new Set(winners.map(pair => pair.toSorted().join(' and ')))
  const meeting = names.flatMap((a, index) => names.slice(index + 1).map(b => [a, b].toSorted().join(' and ')))
  const open = meeting.filter(pair => !decided.has(pair) && !pair.includes('frame-top') && !pair.includes('ring'))
  assert.deepEqual(open, [])
})

test("the list orders no line where the CSS can't draw it", () => {
  assert.deepEqual(unhonoredOrders(), [])
  // A column's lines are drawn inside its row, so ranking one above a line another row draws is refused, named.
  const hairline = tableLinePrecedence.layers.filter(layer => layer.name === 'column-hairline')
  const layers = [...hairline, ...tableLinePrecedence.layers.filter(layer => layer.name !== 'column-hairline')]
  assert.ok(
    unhonoredOrders({...tableLinePrecedence, layers}).includes(
      "column-hairline ranks above frame-foot, but a column's lines are drawn inside its row, under frame-foot",
    ),
  )
})

test("every z-index in the table's CSS is a layer from the lists, never a number of its own", () => {
  const known = new Set(tableLayerLists.flatMap(list => list.layers.map(layer => layer.name)))
  const found = []
  for (const name of tableStyles) {
    const lines = readFileSync(`${styles}${name}`, 'utf8').split('\n')
    lines.forEach((line, index) => {
      const value = /^\s*z-index: ([^;]+);/u.exec(line)?.[1]
      if (value === undefined) return
      const layer = /^var\(--pk-table-layer-([a-z-]+)\)$/u.exec(value)?.[1]
      // A row's own layer is one of the lines' layers too, set by its kind (table.css).
      if ((layer !== undefined && known.has(layer)) || value === 'var(--pk-table-row-z)') return
      found.push(`${name}:${index + 1}: z-index ${value}`)
    })
  }
  assert.ok(tableStyles.includes('table.css'))
  assert.deepEqual(found, [])
})

test('the generated layers and the guide are current with the lists', () => {
  const script = fileURLToPath(new URL('../scripts/table-layers.mjs', import.meta.url))
  const result = spawnSync(process.execPath, [script, '--check'], {encoding: 'utf8'})
  assert.equal(result.status, 0, result.stderr)
})
