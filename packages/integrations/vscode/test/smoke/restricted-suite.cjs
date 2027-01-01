// Runs inside the extension host of a VS Code whose workspace isn't trusted (see restricted.mjs): Restricted Mode starts
// no backend for the repository or for renderer scenarios, the Projections view lists nothing so its welcome says why,
// and Open Artifact… still opens a saved extraction, whose backend runs nothing.
/* eslint-disable @typescript-eslint/no-require-imports -- VS Code loads extension tests with require() */
const assert = require('node:assert/strict')
const {readFileSync} = require('node:fs')
const path = require('node:path')
const vscode = require('vscode')
const {control, until} = require('./helpers.cjs')

const message = "Projections runs your projections' code as a test runner runs tests. Trust this workspace to run them."

/** The `serve` processes the stand-in CLI recorded (none on Windows, where there's no stand-in). */
function served() {
  const log = process.env.PROJECTIONS_TEST_STARTS
  if (!log) return []
  try {
    return readFileSync(log, 'utf8')
      .split('\n')
      .filter(line => line.startsWith('serve'))
  } catch {
    return []
  }
}

exports.run = async function run() {
  assert.equal(vscode.workspace.isTrusted, false, 'the window opened in Restricted Mode')
  const extension = vscode.extensions.getExtension('githubnext.projections-vscode')
  const api = (await extension.activate()).sidebar
  const counters = () => api.counters()
  const describe = async () => counters()

  // The view's welcome is what Restricted Mode shows: VS Code draws it only while the view lists nothing.
  const welcome = extension.packageJSON.contributes.viewsWelcome.find(
    item => item.view === 'projections.projections' && item.when?.includes('!isWorkspaceTrusted'),
  )
  assert.ok(welcome?.contents.startsWith(`${message}\n[Manage Workspace Trust](command:workbench.trust.manage)`), welcome?.contents)
  await vscode.commands.executeCommand('workbench.view.extension.projections')
  // The side bar asked for the folder's backend as it activated, and was refused.
  await until('the folder backend refused', async () => (counters()['backend.refused.repository'] ?? 0) > 0, 30_000, describe)
  await api.refresh()
  const [rows] = api.rows()
  assert.deepEqual([rows.loaded, rows.projections, rows.invalid, rows.candidates], [false, [], [], []])

  // What else asks for a backend is refused too: the Inspector, renderer scenarios, a command, the Testing view.
  await vscode.commands.executeCommand('projections.openInspector')
  await vscode.commands.executeCommand('projections.openScenarios', vscode.Uri.file(path.resolve(__dirname, '../../../../renderers/api')))
  await until('the scenarios backend refused', async () => (counters()['backend.refused.fixtures'] ?? 0) > 0, 30_000, describe)
  await vscode.commands.executeCommand('projections.enforceRules', vscode.workspace.workspaceFolders[0].uri)
  await vscode.commands.executeCommand('testing.refreshTests')

  // A saved extraction opens as it was saved: its backend runs nothing, so Restricted Mode starts it.
  await vscode.commands.executeCommand('projections.openArtifact', vscode.Uri.file(process.env.PROJECTIONS_TEST_ARTIFACT))
  const artifact = await until('the saved extraction', async () => {
    const summary = await control({op: 'summary'}, 'document')
    return summary.source === 'artifact' && summary.items?.length ? summary : undefined
  })
  assert.ok(
    artifact.items.some(item => item.id === 'workspace:./packages/auth'),
    JSON.stringify(artifact.items),
  )

  // Time for anything started late to show.
  await new Promise(resolve => {
    setTimeout(resolve, 3000)
  })
  const counted = counters()
  assert.equal(counted['backend.start.repository'] ?? 0, 0, JSON.stringify(counted))
  assert.equal(counted['backend.start.fixtures'] ?? 0, 0, JSON.stringify(counted))
  assert.equal(counted['backend.start.document'], 1, JSON.stringify(counted))
  assert.equal(vscode.workspace.isTrusted, false)
  // The processes, where the stand-in CLI recorded them: only the saved document's.
  if (process.env.PROJECTIONS_TEST_STARTS) {
    const recorded = served()
    assert.equal(recorded.length, 1, JSON.stringify(recorded))
    assert.match(recorded[0], /^serve --stdio --document /u)
  }
  assert.deepEqual(api.rows()[0].projections, [])
}
