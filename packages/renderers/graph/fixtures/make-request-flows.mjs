// Regenerates `request-flows-reach-before.json` and `-after.json`: a synthetic Go module of the size go-request-flows
// meets in a real service, about 300 functions in a dozen packages behind 40 routes, 24 tools and 6 background jobs,
// with the feature flags its functions check, the outside systems they call or write, and, as a conventions pass's
// `BoundaryReach` composes them, which of those systems each entry point reaches (`reaches` to `boundary` entities).
// The after revision gives one tool a new write, drops a flag and its check, adds one route and changes the
// explanation (`via`, `path`) of an unchanged reach, which is volatile and so not a change.
//
//   node renderers/graph/fixtures/make-request-flows.mjs
import {writeFileSync} from 'node:fs'
import path from 'node:path'
import {fileURLToPath} from 'node:url'

const here = path.dirname(fileURLToPath(import.meta.url))
const module = 'example.com/market'

/** A deterministic pseudo-random sequence (Park–Miller), so the fixture is the same on every run. */
function sequence(seed) {
  let state = seed
  return () => (state = (state * 16807) % 2147483647) / 2147483647
}

const packages = ['api', 'tools', 'jobs', 'orders', 'catalog', 'payments', 'accounts', 'search', 'notify', 'store', 'flags', 'audit']
/** The outside systems, the sink each is, and the packages whose functions call or write it. */
const systems = [
  {slug: 'sql', system: 'SQL', kind: 'database', owners: ['store'], writes: true},
  {slug: 'cache', system: 'Cache', kind: 'cache', owners: ['catalog', 'search'], writes: false},
  {slug: 'payments', system: 'Payments', kind: 'web-service', owners: ['payments'], writes: true},
  {slug: 'mail', system: 'Mail', kind: 'web-service', owners: ['notify'], writes: false},
  {slug: 'search-index', system: 'Search index', kind: 'cloud-service', owners: ['search'], writes: true},
  {slug: 'blobs', system: 'Blobs', kind: 'storage', owners: ['audit'], writes: true},
]

function requestFlows(after) {
  const random = sequence(20261212)
  const pick = list => list[Math.floor(random() * list.length)]
  const entities = []
  const relationships = []
  const relate = (from, to, kind, data) => {
    const id = `${kind}:${from}->${to}`
    if (!relationships.some(row => row.id === id)) relationships.push({id, kind, from, to, ...(data ? {data} : {})})
  }
  entities.push({id: `module:${module}`, kind: 'module', label: module})
  const functions = new Map(packages.map(name => [name, []]))
  for (const name of packages) {
    const id = `package:${module}/internal/${name}`
    entities.push({id, kind: 'package', label: `internal/${name}`, data: {importPath: `${module}/internal/${name}`}})
    relate(`module:${module}`, id, 'contains')
    const count = {api: 45, tools: 30}[name] ?? 20
    for (let index = 0; index < count; index++) {
      const label = `${name}.step${String(index + 1).padStart(2, '0')}`
      const fn = `func:${module}/internal/${label}`
      const kind = name === 'api' && index < 40 ? 'handler' : 'function'
      entities.push({id: fn, kind, label})
      relate(id, fn, 'contains')
      functions.get(name).push(fn)
    }
  }
  // Each layer calls into the next, and the storage-side packages into the systems they own.
  const layers = [['api', 'tools', 'jobs'], ['orders', 'catalog', 'accounts', 'search'], ['payments', 'notify', 'store', 'audit', 'flags']]
  for (const [index, layer] of layers.entries())
    for (const name of layer)
      for (const fn of functions.get(name)) {
        const next = layers[index + 1]
        if (next) for (let call = 0; call < 2; call++) relate(fn, pick(functions.get(pick(next))), 'calls')
        const siblings = functions.get(name).filter(other => other < fn)
        if (siblings.length && random() < 0.4) relate(fn, pick(siblings), 'calls')
      }
  for (const {slug, system, kind, owners, writes} of systems) {
    const sink = `sink:${kind}:${slug}`
    entities.push({id: sink, kind, label: system})
    for (const owner of owners)
      for (const fn of functions.get(owner).slice(0, 6)) relate(fn, sink, writes && random() < 0.5 ? 'writes' : 'reads', {sink: kind})
  }
  // The flags functions check; the after revision removes `legacy_checkout` and its check.
  const flags = Array.from({length: 24}, (_, index) => `flag_${String(index + 1).padStart(2, '0')}`)
  flags.push('legacy_checkout')
  for (const flag of flags) {
    // Picked in both revisions, so the sequence stays the same after it.
    const checker = pick(functions.get(pick(['orders', 'catalog', 'accounts', 'search'])))
    if (after && flag === 'legacy_checkout') continue
    entities.push({id: `flag:${flag}`, kind: 'flag', label: flag, data: {provider: 'Flags.Enabled'}})
    relate(checker, `flag:${flag}`, 'gated-by')
  }
  // Entry points: routes to handlers, tools and background jobs to their functions.
  const methods = ['GET', 'POST', 'PUT', 'DELETE']
  const resources = ['items', 'orders', 'carts', 'accounts', 'reviews', 'sellers', 'coupons', 'shipments', 'returns', 'reports']
  const entries = []
  for (let index = 0; index < 40; index++) {
    const route = `${methods[index % 4]} /api/${resources[Math.floor(index / 4)]}${index % 2 ? '/{id}' : ''}`
    entries.push({id: `route:${route}`, kind: 'route', label: route, to: functions.get('api')[index]})
  }
  for (let index = 0; index < 24; index++) {
    const tool = `${pick(['list', 'get', 'create', 'update'])}_${resources[index % 10]}_${index + 1}`
    entries.push({id: `tool:${tool}`, kind: 'tool', label: tool, to: functions.get('tools')[index]})
  }
  for (let index = 0; index < 6; index++)
    entries.push({id: `background:job-${index + 1}`, kind: 'background', label: `jobs.loop${index + 1}`, to: functions.get('jobs')[index]})
  // Last, so the entry points before it draw the same numbers in both revisions.
  if (after) entries.push({id: 'route:POST /api/exports', kind: 'route', label: 'POST /api/exports', to: functions.get('api')[40]})
  for (const entry of entries) {
    entities.push({id: entry.id, kind: entry.kind, label: entry.label})
    relate(entry.id, entry.to, 'calls')
  }
  // What each entry point reaches, as BoundaryReach finds it, and the route-level summary of the plain built-in.
  const boundaries = new Set()
  const listed = {}
  const payments = JSON.stringify(['payments', 'Payments', true])
  let gained = false
  for (const entry of entries) {
    const reached = new Set()
    const count = 1 + Math.floor(random() * 3)
    for (let index = 0; index < count; index++) {
      const {slug, system, writes} = pick(systems)
      reached.add(JSON.stringify([slug, system, writes && random() < 0.5]))
    }
    // The first tool that doesn't write to Payments starts to.
    if (after && !gained && entry.kind === 'tool' && !reached.has(payments)) {
      reached.add(payments)
      gained = true
    }
    if (after && entry.id === 'route:POST /api/exports') reached.add(JSON.stringify(['blobs', 'Blobs', true]))
    for (const value of reached) {
      const [slug, system, write] = JSON.parse(value)
      const boundary = `boundary:${slug}:${write ? 'write' : 'call'}`
      if (!boundaries.has(boundary)) {
        boundaries.add(boundary)
        const {kind} = systems.find(item => item.slug === slug)
        const category = {'web-service': 'http', 'cloud-service': 'service'}[kind] ?? kind
        entities.push({id: boundary, kind: 'boundary', label: `${system} ${write ? 'write' : 'call'}`, data: {system, write, category}})
      }
      // The first route's explanation changes in the after revision; the reach itself doesn't.
      const via = after && entry === entries[0] ? 'orders.step02' : 'orders.step01'
      relate(entry.id, boundary, 'reaches', {via, path: [entry.label, via]})
      if (entry.kind === 'route') (listed[entry.id] ??= new Set()).add(system)
    }
  }
  const reaches = Object.fromEntries(
    Object.entries(listed)
      .sort(([a], [b]) => (a < b ? -1 : 1))
      .map(([id, names]) => [id, [...names].sort()]),
  )
  return {
    schema: 'architecture/v0',
    protocolVersion: 0,
    presence: 'present',
    metadata: {detail: 'functions', ecosystem: 'go', frameworks: ['net/http'], module, reaches},
    volatile: [
      {collection: 'relationships', kinds: ['reaches'], path: '/data/path'},
      {collection: 'relationships', kinds: ['reaches'], path: '/data/via'},
    ],
    entities: entities.sort((a, b) => (a.id < b.id ? -1 : 1)),
    relationships: relationships.sort((a, b) => (a.id < b.id ? -1 : 1)),
  }
}

for (const [name, after] of [
  ['before', false],
  ['after', true],
])
  writeFileSync(path.join(here, `request-flows-reach-${name}.json`), `${JSON.stringify(requestFlows(after), null, 2)}\n`)
