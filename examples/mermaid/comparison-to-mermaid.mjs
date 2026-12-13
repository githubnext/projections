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
const [labelsBefore, labelsAfter] = [before, after].map(side => new Map(side.entities.map(({id, label}) => [id, label])))

// Changed items by ID, each modified one with what it was. Expected variation isn't a change; a rename, split or merge
// shows as modified, under its new IDs, and what it replaced is gone: a relationship to an old ID leads to its successor.
const [changed, successors, renamed] = [new Map(), new Map(), new Map()]
for (const change of document.comparison.changes) {
  if (change.status === 'unchanged' && change.correspondence === 'exact') continue
  const status = change.status === 'unchanged' ? 'modified' : change.status
  const olds = status === 'modified' ? change.before.map(id => earlier.get(id)) : []
  for (const id of change.status === 'removed' ? change.before : change.after) changed.set(id, {status, olds})
  if (change.status === 'removed') continue
  if (change.before.length === 1 && change.after.length === 1) renamed.set(change.before[0], change.after[0])
  for (const gone of change.before.filter(id => !change.after.includes(id))) {
    successors.set(gone, change.after[0])
    entities.delete(gone)
    relationships.delete(gone)
  }
}
const current = id => successors.get(id) ?? id
const ends = ({from, to}) => [current(from), current(to)]

// Changed entities first, then the entities next to each changed item (a relationship's ends, an entity's
// neighbours), one from each item in turn so a busy one doesn't crowd out the rest, until the limit. Each appears once.
const neighbours = new Map()
function neighbour(id, next) {
  if (!neighbours.has(id)) neighbours.set(id, [])
  neighbours.get(id).push(next)
}
for (const relationship of relationships.values()) {
  const [from, to] = ends(relationship)
  neighbour(from, to)
  neighbour(to, from)
}
const wanted = new Set([...changed.keys()].filter(id => entities.has(id)))
const nearby = [...changed.keys()].map(id => (relationships.has(id) ? ends(relationships.get(id)) : (neighbours.get(id) ?? [])))
const longest = Math.max(0, ...nearby.map(list => list.length))
for (let turn = 0; turn < longest && wanted.size < maxNodes; turn++) {
  for (const list of nearby) if (turn < list.length && wanted.size < maxNodes) wanted.add(list[turn])
}
const nodes = new Map([...wanted].slice(0, maxNodes).map((id, index) => [id, `n${index}`]))

/** Text as Mermaid shows it literally inside quotes: its entity codes for the characters it would read otherwise. */
const escape = text => text.replaceAll(/[#"<>&\x60]/gu, character => `#${character.codePointAt(0)};`).replaceAll('\n', '<br/>')
function shown(value) {
  if (typeof value === 'string') return value
  return JSON.stringify(value) ?? 'none'
}
/** Each field that differs between two sets of fields, old → new. */
function differences(old, now) {
  const keys = new Set([...Object.keys(old), ...Object.keys(now)])
  return [...keys]
    .filter(key => JSON.stringify(old[key]) !== JSON.stringify(now[key]))
    .map(key => `${key}: ${shown(old[key])} → ${shown(now[key])}`)
}
/** A relationship's end that moved (not just renamed), by label on each side, or by ID where the labels are the same. */
function moved(key, old, item) {
  if ((renamed.get(old[key]) ?? old[key]) === item[key]) return []
  const [was, now] = [labelsBefore.get(old[key]), labelsAfter.get(item[key])]
  return was === now ? [`${key}: ${old[key]} → ${item[key]}`] : [`${key}: ${shown(was)} → ${shown(now)}`]
}
/** An item's text: its label as declared, then what a modification changed, old → new: its ID and each field. */
function describe(item, olds = []) {
  const was = key => olds.map(old => old[key]).join(', ')
  if (olds.length > 1) return [`${was('label')} → ${item.label}`, `id: ${was('id')} → ${item.id}`]
  const [old] = olds
  if (!old) return [item.label].filter(Boolean)
  const label = old.label === item.label ? item.label : `${shown(old.label)} → ${shown(item.label)}`
  const identity = ({id, kind, confidence}) => ({id, kind, confidence})
  return [
    label,
    ...differences(identity(old), identity(item)),
    ...(item.from === undefined ? [] : [...moved('from', old, item), ...moved('to', old, item)]),
    ...differences(old.data ?? {}, item.data ?? {}),
  ].filter(Boolean)
}
const text = (id, item) => describe(item, changed.get(id)?.olds).map(escape).join('<br/>')
const status = id => changed.get(id)?.status ?? 'unchanged'

const lines = ['flowchart LR']
for (const [id, node] of nodes) lines.push(`  ${node}["${text(id, entities.get(id))}"]:::${status(id)}`)
const [edges, styles] = [[], []]
let hidden = [...changed.keys()].filter(id => entities.has(id) && !nodes.has(id)).length
for (const [id, relationship] of relationships) {
  const [from, to] = ends(relationship).map(end => nodes.get(end))
  if (!from || !to) {
    if (changed.has(id)) hidden++
    continue
  }
  const arrow = arrows[status(id)]
  if (arrow.colour) styles.push(`  linkStyle ${edges.length} stroke:${arrow.colour}`)
  const label = text(id, relationship)
  edges.push(label ? `  ${from} ${arrow.open} "${label}" ${arrow.close} ${to}` : `  ${from} ${arrow.plain} ${to}`)
}
const unchanged = [...entities.keys()].filter(id => !changed.has(id) && !nodes.has(id)).length
if (unchanged > 0) lines.push(`  rest["${unchanged} unchanged"]:::folded`)
if (hidden > 0) lines.push(`  more["${hidden} more changed"]:::folded`)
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
