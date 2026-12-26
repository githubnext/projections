// Summarizes what was alive on the heap at the last full garbage collection a process logged with V8's
// `--trace-gc-object-stats`, which it logs as it runs, so the log survives a process that runs out of heap:
//
//   node --trace-gc-object-stats --max-old-space-size=4096 … > objects.log 2>&1
//   node tools/scripts/gc-object-stats.mjs objects.log [count]
//
// It prints the instance types holding the most bytes (strings, arrays, maps, objects) at that collection.
import {readFileSync} from 'node:fs'
import process from 'node:process'

const DEFAULT_COUNT = 20
const [file, count = DEFAULT_COUNT] = process.argv.slice(2)
if (!file) throw new Error('usage: node tools/scripts/gc-object-stats.mjs <log> [count]')
const byCollection = new Map()
for (const line of readFileSync(file, 'utf8').split('\n')) {
  if (!line.startsWith('{') || !line.includes('"key": "live"') || !line.includes('"instance_type_data"')) continue
  const item = JSON.parse(line)
  const types = byCollection.get(item.id) ?? []
  types.push(item)
  byCollection.set(item.id, types)
}
const last = [...byCollection.keys()].at(-1)
if (last === undefined) throw new Error(`no live object statistics in ${file}`)
const types = byCollection.get(last).toSorted((a, b) => b.overall - a.overall)
const total = types.reduce((sum, item) => sum + item.overall, 0)
const mib = bytes => (bytes / 2 ** 20).toFixed(1)
console.log(`collection ${last}: ${mib(total)} MiB live`)
for (const item of types.slice(0, Number(count))) {
  console.log(`${mib(item.overall).padStart(9)} MiB ${String(item.count).padStart(11)} × ${item.instance_type_name}`)
}
