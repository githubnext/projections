// Regenerates `access-map.json`: an architecture of who may reach what, as a downstream repository draws it. Six kinds
// of caller each reach most of sixteen owners of actions (`calls`), and two that are the user also give the consent
// only they may (`consents`): 74 relationships fanning out of one row of six into one of sixteen, so the drawing
// is far wider than a phone and its long edges leave every caller sideways. Labels are as long as real ones.
//
//   node packages/renderers/graph/fixtures/make-access-map.mjs
import {writeFileSync} from 'node:fs'
import path from 'node:path'
import {fileURLToPath} from 'node:url'

const here = path.dirname(fileURLToPath(import.meta.url))

const callers = [
  {id: 'caller:window', label: 'You, in a window', user: true},
  {id: 'caller:browser', label: 'You, in a paired browser or phone', user: true},
  {id: 'caller:terminal', label: 'You, in your terminal', user: true},
  {id: 'caller:agent-shell', label: "An agent's shell", user: false},
  {id: 'caller:outside', label: 'An outside agent (MCP)', user: false},
  {id: 'caller:extension', label: "An extension's dispatch", user: false},
]
const owners = [
  'daemon',
  'threads',
  'settings',
  'workspace',
  'terminal',
  'web-access',
  'git',
  'models',
  'files',
  'notifications',
  'search',
  'pairing',
  'extension:review',
  'extension:tasks',
  'extension:canvas',
  'extension:voice',
].map(name => ({
  id: `owner:${name.startsWith('extension:') ? name : `package:${name}`}`,
  kind: name.startsWith('extension:') ? 'extension' : 'core',
  label: name.replace(/^extension:/, ''),
}))

// The user's three callers call twelve owners each and the other three ten, each its own spread of them; a window and
// a terminal also consent through four: 74 in all.
const relationships = []
for (const [index, caller] of callers.entries()) {
  for (const [at, owner] of owners.entries()) {
    if ((at * 7 + index * 3) % 16 >= (caller.user ? 12 : 10)) continue
    relationships.push({id: `calls:${caller.id}->${owner.id}`, kind: 'calls', from: caller.id, to: owner.id})
  }
}
for (const caller of [callers[0], callers[2]]) {
  for (const owner of owners.filter((_, at) => at % 4 === 1)) {
    relationships.push({id: `consents:${caller.id}->${owner.id}`, kind: 'consents', from: caller.id, to: owner.id})
  }
}
if (relationships.length !== 74) throw new Error(`Expected 74 relationships, made ${relationships.length}`)

const extraction = {
  protocolVersion: 0,
  schema: 'architecture/v0',
  entities: [
    ...callers.map(caller => ({id: caller.id, kind: caller.user ? 'user' : 'agent', label: caller.label})),
    ...owners.map(owner => ({id: owner.id, kind: owner.kind, label: owner.label})),
  ],
  relationships,
}
writeFileSync(path.join(here, 'access-map.json'), `${JSON.stringify(extraction, null, 2)}\n`)
