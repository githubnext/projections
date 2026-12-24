// Attributes a function's inclusive time in a CPU profile (`node --cpu-prof`) to the call paths that reach it: for each
// sample inside the function, the few frames above its outermost call. Given a second profile, prints how much longer
// each path takes there, so the paths through which one analysis does more of the same work stand out.
//
//   node tools/scripts/cpu-profile-callers.mjs <dir> <function> [depth] [second dir]
import {readFileSync, readdirSync} from 'node:fs'
import path from 'node:path'
import process from 'node:process'

const DEFAULT_DEPTH = 6
const TOP_PATHS = 30
const MICROSECONDS_PER_MS = 1000

/** The time spent under `name`, in ms, by the `depth` frames above its outermost call, innermost first. */
function callers(directory, name, depth) {
  const file = readdirSync(directory).find(item => item.endsWith('.cpuprofile'))
  if (!file) throw new Error(`no .cpuprofile in ${directory}`)
  const profile = JSON.parse(readFileSync(path.join(directory, file), 'utf8'))
  const byId = new Map(profile.nodes.map(node => [node.id, node]))
  const parent = new Map()
  for (const node of profile.nodes) for (const child of node.children ?? []) parent.set(child, node.id)
  const frame = id => {
    const call = byId.get(id).callFrame
    return `${call.functionName || '(anonymous)'} ${call.url.split('/').pop()}:${call.lineNumber + 1}`
  }
  const paths = new Map()
  profile.samples.forEach((id, index) => {
    // Outermost first, so the first match is the outermost call.
    const stack = []
    for (let at = id; at !== undefined; at = parent.get(at)) stack.unshift(at)
    const at = stack.findIndex(item => byId.get(item).callFrame.functionName === name)
    if (at < 0) return
    const key = stack
      .slice(Math.max(0, at - depth), at)
      .toReversed()
      .map(frame)
      .join(' ← ')
    paths.set(key, (paths.get(key) ?? 0) + (profile.timeDeltas[index] ?? 0) / MICROSECONDS_PER_MS)
  })
  return paths
}

const [directory, name, depth = DEFAULT_DEPTH, second] = process.argv.slice(2)
if (!directory || !name) throw new Error('usage: node tools/scripts/cpu-profile-callers.mjs <dir> <function> [depth] [second dir]')
const first = callers(directory, name, Number(depth))
const other = second ? callers(second, name, Number(depth)) : undefined
const rows = [...new Set([...first.keys(), ...(other?.keys() ?? [])])]
  .map(key => ({key, time: (other ?? first).get(key) ?? 0, extra: other ? (other.get(key) ?? 0) - (first.get(key) ?? 0) : 0}))
  .toSorted((a, b) => (other ? b.extra - a.extra : b.time - a.time))
  .slice(0, TOP_PATHS)
for (const row of rows) {
  const extra = other ? `+${row.extra.toFixed(0).padStart(6)} ms ` : ''
  console.log(`${extra}${row.time.toFixed(0).padStart(7)} ms  ${row.key}`)
}
