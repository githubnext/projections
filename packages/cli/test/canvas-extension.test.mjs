// The Copilot app canvas extension the CLI installs (packages/integrations/copilot-canvas/extension.mjs), loaded with a
// stand-in for the app's extension SDK and a fake `projections` CLI.
import assert from 'node:assert/strict'
import {chmod, mkdtemp, readFile, rm, writeFile} from 'node:fs/promises'
import {registerHooks} from 'node:module'
import {tmpdir} from 'node:os'
import {join} from 'node:path'
import {test} from 'node:test'
import {pathToFileURL} from 'node:url'

const extension = new URL('../../integrations/copilot-canvas/extension.mjs', import.meta.url)

/** Loads the extension in `workspace` (the session's workspace), returning the canvas it creates. */
async function load(workspace) {
  const sdk = join(workspace, 'sdk.mjs')
  await writeFile(
    sdk,
    `export class CanvasError extends Error {}
export function createCanvas(config) { globalThis.projectionsCanvas = config; return config }
export async function joinSession() { return {workspacePath: ${JSON.stringify(workspace)}} }
`,
  )
  const hooks = registerHooks({
    resolve: (specifier, context, next) =>
      specifier === '@github/copilot-sdk/extension' ? {url: pathToFileURL(sdk).href, shortCircuit: true} : next(specifier, context),
  })
  try {
    await import(`${extension.href}?${Date.now()}`)
  } finally {
    hooks.deregister()
  }
  return globalThis.projectionsCanvas
}

test(
  'canvases opened together keep every instance in a whole record, and a damaged record is ignored',
  {skip: process.platform === 'win32'},
  async () => {
    const workspace = await mkdtemp(join(tmpdir(), 'projections-canvas-test-'))
    const previous = process.env.PROJECTIONS_CLI
    try {
      const cli = join(workspace, 'projections')
      await writeFile(
        cli,
        `#!/bin/sh
if [ "$1" = mcp ]; then echo '{"jsonrpc":"2.0","id":2,"result":{"tools":[]}}'; cat >/dev/null; exit 0; fi
echo '{"url":"http://127.0.0.1:1/"}'
`,
      )
      await chmod(cli, 0o755)
      process.env.PROJECTIONS_CLI = cli
      const canvas = await load(workspace)
      const open = index =>
        canvas.open({
          instanceId: `canvas-${index}`,
          input: {projection: `p${index}`, viewer: `v${index}`},
          session: {workingDirectory: workspace},
        })
      // Each start of the CLI goes through the canvas's `launch`, which says on standard error how it ended.
      const said = []
      const write = process.stderr.write
      process.stderr.write = (chunk, ...rest) => {
        said.push(String(chunk))
        return write.call(process.stderr, chunk, ...rest)
      }
      try {
        await Promise.all([0, 1, 2, 3].map(open))
      } finally {
        process.stderr.write = write
      }
      assert.equal(
        said.filter(line => line === `projections canvas: Opening the canvas on the viewer: ${cli} in ${workspace}, exited 0\n`).length,
        4,
      )
      const record = join(workspace, 'projections-canvas.json')
      const shown = JSON.parse(await readFile(record, 'utf8'))
      assert.deepEqual(Object.keys(shown).toSorted(), ['canvas-0', 'canvas-1', 'canvas-2', 'canvas-3'])

      await writeFile(record, '{"canvas-0":"{}"}garbage')
      assert.equal((await open(4)).url, 'http://127.0.0.1:1/')
      assert.deepEqual(Object.keys(JSON.parse(await readFile(record, 'utf8'))), ['canvas-4'])
    } finally {
      if (previous === undefined) delete process.env.PROJECTIONS_CLI
      else process.env.PROJECTIONS_CLI = previous
      await rm(workspace, {recursive: true, force: true})
    }
  },
)

test(
  "the screenshot action's colorMode is --color-mode, or --theme for a CLI from before it",
  {skip: process.platform === 'win32'},
  async () => {
    const workspace = await mkdtemp(join(tmpdir(), 'projections-canvas-test-'))
    const saved = {cli: process.env.PROJECTIONS_CLI, log: process.env.STAND_IN_LOG, old: process.env.STAND_IN_OLD}
    delete process.env.STAND_IN_OUTSIDE
    try {
      const cli = join(workspace, 'projections')
      const log = join(workspace, 'calls.log')
      // A stand-in CLI: it logs each screenshot's arguments, writes its image, and, as one from before --color-mode,
      // refuses it before doing anything.
      await writeFile(
        cli,
        `#!/bin/sh
if [ "$1" = mcp ] || [ "$3" = mcp ]; then { [ -z "$STAND_IN_OUTSIDE" ] || [ "$1" = --root ]; } && echo '{"jsonrpc":"2.0","id":1,"result":{"_meta":{"builtInThemes":["projector","github"]}}}'; echo '{"jsonrpc":"2.0","id":2,"result":{"tools":[]}}'; cat >/dev/null; exit 0; fi
echo "$*" >> "$STAND_IN_LOG"
case " $* " in *" --color-mode "*) if [ -n "$STAND_IN_OLD" ]; then echo "error: unexpected argument '--color-mode' found" >&2; exit 2; fi;; esac
previous=""
for argument in "$@"; do if [ "$previous" = --out ]; then printf PNG > "$argument"; fi; previous="$argument"; done
echo Rendered
`,
      )
      await chmod(cli, 0o755)
      Object.assign(process.env, {PROJECTIONS_CLI: cli, STAND_IN_LOG: log})
      const canvas = await load(workspace)
      const screenshot = canvas.actions.find(action => action.name === 'screenshot')
      const shoot = () =>
        screenshot.handler({instanceId: 'shot', input: {viewer: 'v', colorMode: 'dark'}, session: {workingDirectory: workspace}})
      const calls = async () => (await readFile(log, 'utf8')).trim().split('\n')

      assert.equal((await shoot()).resultType, 'success')
      assert.deepEqual(
        (await calls()).map(call => call.replace(/--out \S+ /u, '')),
        ['view screenshot --viewer v --color-mode dark'],
      )

      // A theme goes to --theme, beside the color mode.
      await rm(log)
      const take = async input => {
        await screenshot.handler({instanceId: 'shot', input: {viewer: 'v', ...input}, session: {workingDirectory: workspace}})
        return (await calls()).at(-1).replace(/--out \S+ /u, '')
      }
      assert.equal(await take({colorMode: 'dark', theme: 'github'}), 'view screenshot --viewer v --color-mode dark --theme github')
      // Never a file: anything but a name the CLI lists or JSON is refused before the CLI runs, a bare word included.
      const before = (await calls()).length
      await assert.rejects(() => take({theme: '../site.json'}))
      await assert.rejects(() => take({theme: 'site'}))
      // A color mode is colorMode's, never theme's.
      await assert.rejects(() => take({theme: 'light'}))
      assert.equal((await calls()).length, before)

      await rm(log)
      process.env.STAND_IN_OLD = '1'
      assert.equal((await shoot()).resultType, 'success')
      assert.deepEqual(
        (await calls()).map(call => call.replace(/--out \S+ /u, '')),
        ['view screenshot --viewer v --color-mode dark', 'view screenshot --viewer v --theme dark'],
      )
      // A theme such a CLI can't draw in fails, rather than drawing without it.
      const tried = (await calls()).length
      await assert.rejects(() => take({colorMode: 'dark', theme: 'github'}))
      assert.equal((await calls()).length, tried + 1)

      // Started outside any repository, the canvas asks the CLI for the themes' names in the project it draws.
      delete process.env.STAND_IN_OLD
      process.env.STAND_IN_OUTSIDE = '1'
      const outside = (await load(workspace)).actions.find(action => action.name === 'screenshot')
      delete process.env.STAND_IN_OUTSIDE
      await outside.handler({instanceId: 'shot', input: {viewer: 'v', theme: 'github'}, session: {workingDirectory: workspace}})
      assert.equal((await calls()).at(-1).replace(/--out \S+ /u, ''), 'view screenshot --viewer v --theme github')
      // An action that names its project (`--root`) asks the CLI there.
      process.env.STAND_IN_OUTSIDE = '1'
      await outside.handler({
        instanceId: 'shot',
        input: {viewer: 'v', theme: 'github', project: workspace},
        session: {workingDirectory: workspace},
      })
      delete process.env.STAND_IN_OUTSIDE
      assert.equal((await calls()).at(-1).replace(/--out \S+ /u, ''), `--root ${workspace} view screenshot --viewer v --theme github`)
    } finally {
      if (saved.cli === undefined) delete process.env.PROJECTIONS_CLI
      else process.env.PROJECTIONS_CLI = saved.cli
      if (saved.log === undefined) delete process.env.STAND_IN_LOG
      else process.env.STAND_IN_LOG = saved.log
      if (saved.old === undefined) delete process.env.STAND_IN_OLD
      else process.env.STAND_IN_OLD = saved.old
      await rm(workspace, {recursive: true, force: true})
    }
  },
)
