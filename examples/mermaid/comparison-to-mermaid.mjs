// Prints a Mermaid flowchart of what a comparison changed: every changed item, the unchanged items next to them, and
// one node for the rest. Reads what `projections compare --json` (or `--output`) writes for a graph-shaped
// projection, from a file or standard input: node comparison-to-mermaid.mjs comparison.json > changes.mmd
import {readFileSync} from 'node:fs'

/** The most items to draw; the rest fold into one node. */
const maxNodes = 24
/** The arrow for a relationship by status, without a label and on either side of one, and its colour. */
const arrows = {
  added: {plain: '==>', open: '==', close: '==>', colour: '#1a7f37'},
  removed: {plain: '-.->', open: '-.', close: '.->', colour: '#cf222e'},
  modified: {plain: '-->', open: '--', close: '-->', colour: '#9a6700'},
  unchanged: {plain: '-->', open: '--', close: '-->'},
}

const document = JSON.parse(readFileSync(process.argv[2] ?? 0, 'utf8'))
if (document.format !== 'projections.comparison') throw new Error('Expected a projections.comparison document')
const [before, after] = [document.before.extraction, document.after.extraction]
const byId = items => items.map(item => [item.id, item])
const entities = new Map([...byId(before.entities), ...byId(after.entities)])
const relationships = new Map([...byId(before.relationships), ...byId(after.relationships)])
const earlier = new Map([...byId(before.entities), ...byId(before.relationships)])

// Changed items by ID. Expected variation isn't a change; a rename, split or merge shows as modified, under its new IDs.
const [changed, replaced] = [new Map(), new Set()]
for (const change of document.comparison.changes) {
  if (change.status === 'unchanged' && change.correspondence === 'exact') continue
  const status = change.status === 'unchanged' ? 'modified' : change.status
  const old = change.before.length === 1 ? earlier.get(change.before[0]) : undefined
  for (const id of change.status === 'removed' ? change.before : change.after) changed.set(id, {status, old})
  if (change.status !== 'removed') for (const id of change.before) replaced.add(id)
}

// Changed entities, then the entities next to each changed item (a relationship's ends, an entity's neighbours),
// one from each item in turn so a busy one doesn't crowd out the rest. Each appears once.
const links = [...relationships.values()]
function next(id) {
  const relationship = relationships.get(id)
  if (relationship) return [relationship.from, relationship.to]
  return links.flatMap(({from, to}) => [from === id ? to : [], to === id ? from : []]).flat()
}
const changedEntities = [...changed.keys()].filter(id => entities.has(id))
const nearby = [...changed.keys()].map(next)
const turns = Array.from({length: Math.max(0, ...nearby.map(list => list.length))}, (_, turn) => nearby.map(list => list[turn] ?? []))
const wanted = new Set([...changedEntities, ...turns.flat(2)])
const nodes = new Map([...wanted].slice(0, maxNodes).map((id, index) => [id, `n${index}`]))

/** Text as Mermaid shows it literally inside quotes: its entity codes for the characters it would read otherwise. */
const escape = text => text.replaceAll(/[#"<>&\x60]/gu, character => `#${character.codePointAt(0)};`).replaceAll('\n', '<br/>')
function shown(value) {
  if (typeof value === 'string') return value
  return JSON.stringify(value) ?? 'none'
}
/** An item's text: its label as declared, then each field a modification changed, old → new. */
function describe(item, old) {
  if (!old) return [item.label].filter(Boolean)
  const keys = new Set([...Object.keys(old.data ?? {}), ...Object.keys(item.data ?? {})])
  const fields = [...keys].filter(key => JSON.stringify(old.data?.[key]) !== JSON.stringify(item.data?.[key]))
  const label = old.label === item.label ? item.label : `${shown(old.label)} → ${shown(item.label)}`
  return [label, ...fields.map(key => `${key}: ${shown(old.data?.[key])} → ${shown(item.data?.[key])}`)].filter(Boolean)
}
const text = (id, item) => describe(item, changed.get(id)?.old).map(escape).join('<br/>')
const status = id => changed.get(id)?.status ?? 'unchanged'

const lines = ['flowchart LR']
for (const [id, node] of nodes) lines.push(`  ${node}["${text(id, entities.get(id))}"]:::${status(id)}`)
const hidden = changedEntities.filter(id => !nodes.has(id)).length
const unchanged = [...entities.keys()].filter(id => !changed.has(id) && !replaced.has(id) && !nodes.has(id)).length
if (unchanged > 0) lines.push(`  rest["${unchanged} unchanged"]:::folded`)
if (hidden > 0) lines.push(`  more["${hidden} more changed"]:::folded`)
const [edges, styles] = [[], []]
for (const [id, relationship] of relationships) {
  const [from, to] = [nodes.get(relationship.from), nodes.get(relationship.to)]
  if (!from || !to) continue
  const arrow = arrows[status(id)]
  if (arrow.colour) styles.push(`  linkStyle ${edges.length} stroke:${arrow.colour}`)
  const label = text(id, relationship)
  edges.push(label ? `  ${from} ${arrow.open} "${label}" ${arrow.close} ${to}` : `  ${from} ${arrow.plain} ${to}`)
}
console.log(
  [
    ...lines,
    ...edges,
    ...styles,
    '  classDef added fill:#dafbe1,stroke:#1a7f37,color:#1f2328',
    '  classDef removed fill:#ffebe9,stroke:#cf222e,color:#1f2328,stroke-dasharray:4 3',
    '  classDef modified fill:#fff8c5,stroke:#9a6700,color:#1f2328',
    '  classDef unchanged fill:#f6f8fa,stroke:#d1d9e0,color:#1f2328',
    '  classDef folded fill:none,stroke:#d1d9e0,color:#59636e,stroke-dasharray:4 3',
  ].join('\n'),
)
