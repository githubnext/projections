// A comparison without changes says what its projection tracks, so it never reads as the change changing nothing: the
// host's summary, the renderer's pane and the agent's current view all say the noun the definition declares
// (`presentation.noun`), else its title. Both commits share one tree, so neither projection has a change.
import {test, expect, type Page} from '@playwright/test'
import {execFileSync, spawn, type ChildProcess} from 'node:child_process'
import {mkdirSync, mkdtempSync, rmSync, writeFileSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join} from 'node:path'
import {createInterface} from 'node:readline'
import {checked, cliPath, required} from './support.js'
import {isCurrentView} from './viewer-state.js'
import {controlHeaders} from './viewer-control.js'

const cli = cliPath()
let repository: string
let cache: string
let viewer: ChildProcess
let url: string
/** A commit whose tree is HEAD's: nothing either projection describes changed. */
let same: string

const write = (path: string, value: unknown) => {
  mkdirSync(join(repository, path, '..'), {recursive: true})
  writeFileSync(join(repository, path), JSON.stringify(value))
}
const git = (...args: string[]) =>
  execFileSync('git', ['-c', 'user.name=Viewer', '-c', 'user.email=viewer@example.invalid', ...args], {cwd: repository, stdio: 'pipe'})

test.beforeAll(async () => {
  repository = mkdtempSync(join(tmpdir(), 'projections-no-changes-'))
  cache = mkdtempSync(join(tmpdir(), 'projections-no-changes-cache-'))
  write('package.json', {name: 'root', private: true, workspaces: ['packages/*']})
  write('packages/a/package.json', {name: 'a', version: '1.0.0'})
  write('packages/b/package.json', {name: 'b', version: '1.0.0', dependencies: {a: 'workspace:*'}})
  // The definition's own noun replaces its built-in extractor's (dependencies).
  write('.github/projections/packages/projection.json', {
    id: 'packages',
    title: 'Package map',
    extractor: 'workspace-dependencies',
    renderer: 'dependencies',
    presentation: {noun: {singular: 'package', plural: 'packages'}},
  })
  // The repository map's extractor has no noun, and its definition declares none: it names its title.
  write('.github/projections/files/projection.json', {
    id: 'files',
    title: 'File map',
    extractor: 'repository-map',
    renderer: 'file-packing',
  })
  git('init', '-q', '--initial-branch=main')
  git('add', '.')
  git('commit', '-qm', 'Add the projections')
  same = git('commit-tree', 'HEAD^{tree}', '-p', 'HEAD', '-m', 'Change nothing they track').toString().trim()
  viewer = spawn(cli, ['view', '--trust', '-p', 'packages'], {
    cwd: repository,
    env: {...process.env, PROJECTIONS_CACHE_DIR: cache},
    stdio: ['ignore', 'pipe', 'inherit'],
  })
  url = await new Promise<string>((resolve, reject) => {
    viewer.once('exit', code => reject(new Error(`projections view exited with ${code}`)))
    createInterface({input: required(viewer.stdout, "The viewer's standard output")}).once('line', resolve)
  })
})

test.afterAll(async () => {
  // Unset when beforeAll failed before starting it.
  const running = viewer as ChildProcess | undefined
  if (running?.exitCode === null && running.signalCode === null) {
    const exited = new Promise(resolve => {
      running.once('exit', resolve)
    })
    running.kill()
    await exited
  }
  for (const directory of [repository, cache]) rmSync(directory, {recursive: true, force: true, maxRetries: 10, retryDelay: 200})
})

/** A request to the viewer as the CLI makes it: with its control key, which only its control endpoints need. */
function request(path: string, body?: unknown) {
  return fetch(new URL(path, url), {
    method: body === undefined ? 'GET' : 'POST',
    headers: {...controlHeaders(cache), ...(body === undefined ? {} : {'content-type': 'application/json'})},
    ...(body === undefined ? {} : {body: JSON.stringify(body)}),
  })
}

/** Opens `projection`'s comparison of HEAD with the commit that shares its tree, in the Changes scope. */
async function open(page: Page, projection: string) {
  expect((await request('control/show', {projection, before: 'HEAD', after: same})).status).toBe(200)
  await page.goto(url)
  await expect(page.locator('.ph')).toHaveAttribute('data-renderer-status', 'ready', {timeout: 60_000})
}

/** What the summary, the renderer's pane and the agent's current view say, once the page reported it. */
async function expectSaid(page: Page, heading: string) {
  const sentence = `${heading}. Both revisions present the same items.`
  await expect(page.locator('.ph-no-changes')).toContainText(sentence)
  const pane = page.locator('.ph iframe').first().contentFrame().locator('[data-no-changes]')
  await expect(pane.getByRole('heading')).toHaveText(heading)
  await expect(pane).toContainText('Both revisions present the same items.')
  // The agent reads what the page reports, once it has.
  await expect
    .poll(
      async () =>
        checked(await (await request('control/tool/current_view', {})).json(), isCurrentView, 'The current_view result').content[0].text,
    )
    .toContain(sentence)
}

test("a definition's noun scopes the summary, the renderer's pane and the agent's view", async ({page}) => {
  await open(page, 'packages')
  await expectSaid(page, 'No package changes')
})

test('without a noun, the summary, the pane and the agent name the projection', async ({page}) => {
  await open(page, 'files')
  await expectSaid(page, 'No changes tracked by “File map”')
})
