// Compares two CPU profiles (`node --cpu-prof`) of the same work by each function's inclusive time, and prints the
// functions that take longer in the second, most first: where one analysis's extra time goes against another's.
//
//   node --cpu-prof --cpu-prof-dir=checked …   then   node --cpu-prof --cpu-prof-dir=syntax-first …
//   node tools/scripts/cpu-profile-diff.mjs checked syntax-first [count] [minimum ms]
import {readFileSync, readdirSync} from 'node:fs'
import path from 'node:path'
import process from 'node:process'

const DEFAULT_COUNT = 40
const DEFAULT_MINIMUM_MS = 20
const MICROSECONDS_PER_MS = 1000

/** Each function's inclusive time in a directory's one profile, in ms, by name and place; and the profile's total. */
function inclusive(directory) {
  const file = readdirSync(directory).find(name => name.endsWith('.cpuprofile'))
  if (!file) throw new Error(`no .cpuprofile in ${directory}`)
  const profile = JSON.parse(readFileSync(path.join(directory, file), 'utf8'))
  const byId = new Map(profile.nodes.map(node => [node.id, node]))
  const parent = new Map()
  for (const node of profile.nodes) for (const child of node.children ?? []) parent.set(child, node.id)
  const times = new Map()
  let total = 0
  profile.samples.forEach((id, index) => {
    const ms = (profile.timeDeltas[index] ?? 0) / MICROSECONDS_PER_MS
    total += ms
    // A recursive function counts once per sample.
    const seen = new Set()
    for (let at = id; at !== undefined; at = parent.get(at)) {
      const frame = byId.get(at).callFrame
      const key = `${frame.functionName || '(anonymous)'} ${frame.url.split('/').pop()}:${frame.lineNumber + 1}`
      if (seen.has(key)) continue
      seen.add(key)
      times.set(key, (times.get(key) ?? 0) + ms)
    }
  })
  return {times, total}
}

const [first, second, count = DEFAULT_COUNT, minimum = DEFAULT_MINIMUM_MS] = process.argv.slice(2)
if (!first || !second) throw new Error('usage: node tools/scripts/cpu-profile-diff.mjs <first dir> <second dir> [count] [minimum ms]')
const before = inclusive(first)
const after = inclusive(second)
console.log(`total: ${before.total.toFixed(0)} ms → ${after.total.toFixed(0)} ms`)
const rows = [...new Set([...before.times.keys(), ...after.times.keys()])]
  .map(key => ({key, extra: (after.times.get(key) ?? 0) - (before.times.get(key) ?? 0), time: after.times.get(key) ?? 0}))
  .filter(row => row.extra >= Number(minimum))
  .toSorted((a, b) => b.extra - a.extra)
  .slice(0, Number(count))
for (const row of rows) console.log(`+${row.extra.toFixed(0).padStart(7)} ms (${row.time.toFixed(0).padStart(7)} ms) ${row.key}`)
