// FolderModel's picks, run in Node: the folder model and the CLI response decoder bundled with a stand-in for VS Code's
// event emitter (the only part of `vscode` a pick uses), against a backend whose answers the test releases.
import assert from 'node:assert/strict'
import {test} from 'node:test'
import {fileURLToPath} from 'node:url'
import {build} from 'esbuild'
import {described, listed} from './view-facts.mjs'
import {setImmediate as settled} from 'node:timers/promises'

const events = {
  name: 'vscode-events',
  setup(builder) {
    // eslint-disable-next-line regexp/require-unicode-regexp -- esbuild's filters are Go regular expressions, without flags
    builder.onResolve({filter: /^vscode$/}, () => ({path: 'vscode', namespace: 'stand-in'}))
    // eslint-disable-next-line regexp/require-unicode-regexp -- as above
    builder.onLoad({filter: /.*/, namespace: 'stand-in'}, () => ({
      contents: `export class EventEmitter {
        listeners = new Set()
        event = listener => (this.listeners.add(listener), {dispose: () => this.listeners.delete(listener)})
        fire(value) { for (const listener of this.listeners) listener(value) }
        dispose() { this.listeners.clear() }
      }`,
    }))
  },
}
const {outputFiles} = await build({
  entryPoints: [fileURLToPath(new URL('../src/folder-model.ts', import.meta.url))],
  bundle: true,
  platform: 'node',
  format: 'esm',
  write: false,
  plugins: [events],
})
const {FolderModel} = await import(`data:text/javascript;base64,${Buffer.from(outputFiles[0].contents).toString('base64')}`)

const base = 'a'.repeat(40)
const reviewed = {id: 'pr:12', pair: {before: base, after: 'b'.repeat(40)}, title: '#12 Fix login'}
const pushed = {...reviewed, pair: {before: base, after: 'c'.repeat(40)}}
const other = {id: 'pr:13', pair: {before: base, after: 'd'.repeat(40)}, title: '#13 Other'}

/** The CLI's description of a pick, as it answers `GET /api/view`. */
function answer(choice) {
  const view = described(listed(choice.id, `PR #${choice.id.slice(3)}`, choice.pair), [])
  view.choice.automatic = false
  return {status: 200, body: view}
}

/** A folder model on `reviewed`, whose backend's answers the test settles, counting the updates it sends. */
function folder(context) {
  const asked = []
  const runner = {
    request: ({path}) => {
      // What a refresh reads besides the view: nothing defined, nothing edited.
      if (path.startsWith('/api/definitions?')) {
        const ref = new URLSearchParams(path.split('?')[1]).get('ref')
        const body = {definitions: [], policies: [], rules: [], invalid: [], ref, executionAuthorized: false}
        return Promise.resolve({status: 200, body})
      }
      if (path === '/api/definition-edits') return Promise.resolve({status: 200, body: {edits: {}, prefix: ''}})
      if (!path.startsWith('/api/view?')) return Promise.resolve({status: 404, body: {}})
      const reply = Promise.withResolvers()
      asked.push(reply)
      return reply.promise
    },
    onNotification: () => () => undefined,
  }
  const model = new FolderModel(
    {name: 'fixture', uri: {toString: () => 'file:///fixture', fsPath: '/fixture'}},
    {current: async () => runner, onDidChange: () => () => undefined, dispose: () => undefined},
    {warn: message => assert.fail(message), info: () => undefined},
    {get: () => undefined, update: async () => undefined},
  )
  context.after(() => model.dispose())
  Object.assign(model, {remembered: reviewed, choice: reviewed, pair: reviewed.pair, automatic: false})
  let updates = 0
  model.onDidChange(() => updates++)
  return {model, asked, updates: () => updates}
}

test('the same pull request picked again after a new commit moves open tabs to its new head, once', async context => {
  const {model, asked, updates} = folder(context)
  const picked = model.choose(pushed)
  await settled()
  asked[0].resolve(answer(pushed))
  await picked
  assert.deepEqual(model.pair, pushed.pair)
  assert.equal(updates(), 1)
})

test("when the CLI can't answer, the pick still moves open tabs, once", async context => {
  const {model, asked, updates} = folder(context)
  const picked = model.choose(pushed)
  await settled()
  asked[0].reject(new Error('the backend stopped'))
  await picked
  assert.deepEqual(model.pair, pushed.pair)
  assert.equal(updates(), 1)
})

test("a pick superseded before the CLI answers sends nothing; the later one's answer does", async context => {
  const {model, asked, updates} = folder(context)
  const first = model.choose(pushed)
  const second = model.choose(other)
  await settled()
  asked[1].resolve(answer(other))
  await second
  asked[0].resolve(answer(pushed))
  await first
  assert.deepEqual(model.pair, other.pair)
  assert.equal(updates(), 1)
})

test('the same pull request picked again on the pair already shown sends nothing', async context => {
  const {model, asked, updates} = folder(context)
  const picked = model.choose(reviewed)
  await settled()
  asked[0].resolve(answer(reviewed))
  await picked
  assert.equal(updates(), 0)
})

test('a pick whose pair a refresh already moved the tabs to sends nothing more', async context => {
  const {model, asked, updates} = folder(context)
  const picked = model.choose(pushed)
  await settled()
  // A refresh saw the new commit while the CLI described the pick, and moved the tabs then.
  Object.assign(model, {pair: pushed.pair})
  asked[0].resolve(answer(pushed))
  await picked
  assert.deepEqual(model.pair, pushed.pair)
  assert.equal(updates(), 0)
})

test("a pick's late reply leaves the newer merge base a refresh applied meanwhile, and sends nothing more", async context => {
  const {model, asked, updates} = folder(context)
  const branch = {id: 'branch'}
  const older = {...branch, pair: {before: base, after: 'working-tree'}}
  const newer = {...branch, pair: {before: 'e'.repeat(40), after: 'working-tree'}}
  const picked = model.choose(branch)
  await settled()
  const refreshed = model.refresh()
  await settled()
  asked[1].resolve(answer(newer))
  await refreshed
  assert.deepEqual(model.pair, newer.pair)
  asked[0].resolve(answer(older))
  await picked
  assert.deepEqual(model.pair, newer.pair)
  assert.equal(updates(), 1)
})
