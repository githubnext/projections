// The Restricted Mode smoke test, in a real VS Code whose workspace isn't trusted: the extension starts no backend for
// the repository (nor for renderer scenarios), the Projections view has nothing to list so its welcome says why, and
// Open Artifact… still opens a saved extraction. @vscode/test-electron's runTests always adds --disable-workspace-trust
// (which trusts every workspace), so this starts the VS Code it downloads itself, with the same arguments but that one.
import {downloadAndUnzipVSCode} from '@vscode/test-electron'
import {execFileSync, spawn} from 'node:child_process'
import {chmod, mkdir, mkdtemp, readFile, writeFile} from 'node:fs/promises'
import {tmpdir} from 'node:os'
import {join} from 'node:path'
import {fileURLToPath} from 'node:url'
import {createDemoRepository} from './demo-repo.mjs'

const extension = fileURLToPath(new URL('../../', import.meta.url))
const cli =
  process.env.PROJECTIONS_CLI ??
  fileURLToPath(new URL(`../../../../cli/dist/projections${process.platform === 'win32' ? '.exe' : ''}`, import.meta.url))
const repository = await createDemoRepository(cli)
const scratch = await mkdtemp(join(tmpdir(), 'projections-vscode-restricted-'))
// A saved extraction, made before VS Code starts, for Open Artifact….
const artifact = join(scratch, 'packages.extraction.json')
await writeFile(artifact, execFileSync(cli, ['show', '-p', 'packages', '--json'], {cwd: repository}))
// Every process the extension starts as the CLI, recorded before it runs the real one. A script is an executable only
// where there are shebangs (Node doesn't start a .cmd without a shell): on Windows the extension's own count of the
// backends it started (`probe.ts`) is the only record.
const starts = join(scratch, 'starts.log')
let executable = cli
if (process.platform !== 'win32') {
  executable = join(scratch, 'projections')
  const quote = text => `'${text.replaceAll("'", "'\\''")}'`
  await writeFile(executable, `#!/bin/sh\nprintf '%s\\n' "$*" >> ${quote(starts)}\nexec ${quote(cli)} "$@"\n`)
  await chmod(executable, 0o755)
}
// A fresh profile trusts no folder. Trust is on (the default, said outright), and never asked at startup, so the window
// opens straight into Restricted Mode rather than behind the trust dialog.
// Its own short directory: VS Code's IPC socket in it must fit a Unix socket path (103 characters on macOS).
const user = await mkdtemp(join(tmpdir(), 'pv-user-'))
await mkdir(join(user, 'User'), {recursive: true})
await writeFile(
  join(user, 'User', 'settings.json'),
  JSON.stringify({
    'security.workspace.trust.enabled': true,
    'security.workspace.trust.startupPrompt': 'never',
    'json.schemaDownload.enable': false,
  }),
)
const code = await downloadAndUnzipVSCode({version: process.env.VSCODE_VERSION ?? 'stable', cachePath: join(extension, '.vscode-test')})
// runTests' arguments (node_modules/@vscode/test-electron/out/runTest.js) without --disable-workspace-trust, and
// run.mjs's for a window another covers.
const args = [
  repository,
  '--no-sandbox',
  '--disable-gpu-sandbox',
  '--disable-updates',
  '--skip-welcome',
  '--skip-release-notes',
  '--no-cached-data',
  '--disable-extensions',
  `--user-data-dir=${user}`,
  `--extensions-dir=${join(scratch, 'extensions')}`,
  `--extensionDevelopmentPath=${extension}`,
  `--extensionTestsPath=${fileURLToPath(new URL('./restricted-suite.cjs', import.meta.url))}`,
  '--disable-backgrounding-occluded-windows',
  '--disable-renderer-backgrounding',
  '--disable-background-timer-throttling',
]
const exit = await new Promise((resolve, reject) => {
  const child = spawn(code, args, {
    env: {
      ...process.env,
      PROJECTIONS_CLI: executable,
      PROJECTIONS_TEST_ARTIFACT: artifact,
      PROJECTIONS_TEST_STARTS: process.platform === 'win32' ? '' : starts,
    },
    stdio: 'inherit',
  })
  child.once('error', reject)
  child.once('exit', (status, signal) => resolve(status ?? signal))
})
if (exit !== 0) {
  console.error(`The Restricted Mode smoke test failed (VS Code exited with ${exit})`)
  process.exitCode = 1
} else if (process.platform !== 'win32') {
  // After the window closed: still only the saved document's backend, nothing later.
  const recorded = (await readFile(starts, 'utf8')).split('\n').filter(line => line.startsWith('serve'))
  if (recorded.length !== 1 || !recorded[0].includes('--document')) {
    console.error(`Restricted Mode started these backends: ${JSON.stringify(recorded)}`)
    process.exitCode = 1
  }
}
