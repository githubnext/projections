// A saved comparison in the agent viewer (`projections view --document`): the page presents it with the real renderer
// and full interaction, though no repository is there and nothing is extracted, and names no files.
import {test, expect} from '@playwright/test'
import {execFileSync, spawn, type ChildProcess} from 'node:child_process'
import {copyFileSync, mkdirSync, mkdtempSync, rmSync, writeFileSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join, resolve} from 'node:path'
import {createInterface} from 'node:readline'

const cli = process.env.PROJECTIONS_CLI!
const fixtures = resolve(import.meta.dirname, '../../renderers/graph/fixtures')
let root: string
let viewer: ChildProcess
let url: string

test.beforeAll(async () => {
  root = mkdtempSync(join(tmpdir(), 'projections-viewer-documents-'))
  // A repository whose dependency map is a committed extraction, at two commits; it is removed once compared.
  const repository = join(root, 'repo')
  mkdirSync(join(repository, '.github/projections'), {recursive: true})
  writeFileSync(
    join(repository, '.github/projections/deps.json'),
    JSON.stringify({
      id: 'deps',
      title: 'Dependencies',
      extractor: {command: ['node', '-e', "process.stdout.write(require('fs').readFileSync('deps.json'))"], sources: ['deps.json']},
      renderer: 'dependencies',
    }),
  )
  const git = (...args: string[]) =>
    execFileSync('git', ['-c', 'user.name=Viewer', '-c', 'user.email=viewer@example.invalid', '-c', 'commit.gpgsign=false', ...args], {
      cwd: repository,
      stdio: 'pipe',
    })
  copyFileSync(join(fixtures, 'npm-workspace-v1.json'), join(repository, 'deps.json'))
  git('init', '-q', '--initial-branch=main')
  git('add', '.')
  git('commit', '-qm', 'v1')
  copyFileSync(join(fixtures, 'npm-workspace-v2.json'), join(repository, 'deps.json'))
  git('commit', '-qam', 'v2')
  // A trial's run folder: its documents, outside any repository.
  const run = join(root, 'run')
  mkdirSync(join(run, 'documents'), {recursive: true})
  const saved = execFileSync(cli, ['compare', 'HEAD~1..HEAD', '-p', 'deps', '--trust', '--json'], {cwd: repository, maxBuffer: 64 * 1024 * 1024})
  writeFileSync(join(run, 'documents/deps.json'), saved)
  rmSync(repository, {recursive: true, force: true})
  viewer = spawn(cli, ['view', '--document', 'documents/deps.json', '--mode', 'animated'], {
    cwd: run,
    env: {...process.env, PROJECTIONS_CACHE_DIR: join(root, 'cache')},
    stdio: ['ignore', 'pipe', 'inherit'],
  })
  url = await new Promise<string>((resolve, reject) => {
    viewer.once('exit', code => reject(new Error(`projections view exited with ${code}`)))
    createInterface({input: viewer.stdout!}).once('line', resolve)
  })
})

test.afterAll(async () => {
  const running = viewer as ChildProcess | undefined
  if (running?.exitCode === null && running.signalCode === null) {
    const exited = new Promise(resolve => {
      running.once('exit', resolve)
    })
    running.kill()
    await exited
  }
  rmSync(root, {recursive: true, force: true, maxRetries: 10, retryDelay: 200})
})

const state = async () =>
  (await (await fetch(new URL('control/state', url))).json()) as {page?: {view?: {status?: string}; selection?: string}}

test('a saved comparison plays, selects and discloses its details as a live one does', async ({page}) => {
  await page.goto(url)
  await expect(page.locator('.pi-viewer-header')).toContainText('Dependencies')
  await expect(page.locator('.pi-viewer-compared')).toHaveText('Saved comparison')
  await expect.poll(async () => (await state()).page?.view?.status, {timeout: 30_000}).toBe('ok')
  const frame = page.frameLocator('.ph iframe').first()

  // Progressive disclosure: a summary of transitive packages expands in place.
  const summary = frame.locator('[data-graph-synthetic="transitive:package:express"]')
  await expect(summary).toHaveAttribute('aria-expanded', 'false', {timeout: 15_000})
  await expect(frame.locator('[data-entity-id="package:body-parser"]')).toHaveCount(0)
  await summary.click()
  await expect(frame.locator('[data-entity-id="package:body-parser"]')).toBeVisible()
  await expect(summary).toHaveAttribute('aria-expanded', 'true')

  // Selecting an item reports it, as for any view.
  await frame.locator('[data-entity-id="package:express"]').click()
  await expect.poll(async () => (await state()).page?.selection, {timeout: 10_000}).toBe('package:express')

  // The agent reads that it is a document; the page names no files.
  const current = (await (await fetch(new URL('control/tool/current_view', url), {method: 'POST', body: '{}'})).json()) as {
    content: [{text: string}]
  }
  expect(current.content[0].text).toContain('Document:')
  const text = await page.evaluate(() => document.body.innerText)
  expect(text).not.toContain('deps.json')
  expect(text).not.toContain(root)
})
