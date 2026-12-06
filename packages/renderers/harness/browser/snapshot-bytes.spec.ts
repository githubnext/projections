import {spawnSync} from 'node:child_process'
import {existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join} from 'node:path'
import {fileURLToPath} from 'node:url'
import {expect, test} from '@playwright/test'
import {cli} from '../scripts/inspector.mjs'

/**
 * Same comparison, same PNG, byte for byte: each built-in renderer's first comparison scenario that needs no custom
 * comparator, rendered twice by the CLI (`compare --png`, its default mode and options), each run in its own browser.
 * The CLI draws with Chrome, Chromium or Edge whatever the project, so it runs in one project per platform: desktop
 * Chromium, and on macOS, where CI runs only WebKit, desktop WebKit. On a difference both PNGs are attached.
 */

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value)

const renderers = fileURLToPath(new URL('../../', import.meta.url))
const cases = readdirSync(renderers, {withFileTypes: true})
  .filter(entry => entry.isDirectory() && existsSync(join(renderers, entry.name, 'scenarios.json')))
  .map(entry => entry.name)
  .toSorted()
  .flatMap(directory => {
    const document: unknown = JSON.parse(readFileSync(join(renderers, directory, 'scenarios.json'), 'utf8'))
    if (!isRecord(document) || !Array.isArray(document.scenarios)) return []
    const scenario = document.scenarios
      .filter(isRecord)
      .find(item => item.before !== undefined && item.after !== undefined && item.comparator === undefined)
    const renderer = scenario?.renderer ?? document.renderer
    return scenario && typeof scenario.id === 'string' && typeof renderer === 'string'
      ? [{key: `${directory}/${scenario.id}`, directory, renderer, scenario}]
      : []
  })

const git = (cwd: string, ...args: string[]) => {
  const result = spawnSync(
    'git',
    ['-c', 'user.name=Harness', '-c', 'user.email=harness@example.invalid', '-c', 'commit.gpgsign=false', ...args],
    {
      cwd,
    },
  )
  expect(result.status, String(result.stderr)).toBe(0)
}

test('every built-in renderer has a comparison scenario to snapshot', () => {
  expect(cases.map(item => item.directory)).toContain('api')
})

for (const {key, directory, renderer, scenario} of cases) {
  test(`${key}: its default PNG is the same bytes twice`, async () => {
    const info = test.info()
    test.skip(
      info.project.name !== 'chromium-desktop' && !(process.platform === 'darwin' && info.project.name === 'webkit-desktop'),
      'The CLI draws in Chrome whatever the project: once per platform.',
    )
    test.slow()
    const repository = mkdtempSync(join(tmpdir(), 'projections-harness-snapshot-'))
    try {
      git(repository, 'init', '--quiet', '--template=')
      mkdirSync(join(repository, '.projections'))
      // The definition only names the renderer: the comparison is of the scenario's own extractions.
      writeFileSync(
        join(repository, '.projections/snapshot.json'),
        JSON.stringify({id: 'snapshot', renderer, extractor: {command: ['node', '-e', '']}}),
      )
      git(repository, 'add', '--all')
      git(repository, 'commit', '--quiet', '-m', 'definition')
      const extraction = (side: 'before' | 'after') => {
        const value = scenario[side]
        if (typeof value === 'string') return join(renderers, directory, value)
        const file = join(repository, `${side}.json`)
        writeFileSync(file, JSON.stringify(value))
        return file
      }
      const [before, after] = [extraction('before'), extraction('after')]
      const render = (run: string) => {
        const png = join(repository, `${run}.png`)
        const shot = spawnSync(
          cli,
          ['compare', '-p', 'snapshot', '--before-extraction', before, '--after-extraction', after, '--png', png],
          {
            cwd: repository,
            timeout: 120_000,
          },
        )
        const noBrowser = String(shot.stderr).includes('No Chrome, Chromium or Microsoft Edge was found')
        test.skip(noBrowser && !process.env.CI, 'no Chrome, Chromium or Edge is installed')
        expect(shot.status, String(shot.stderr)).toBe(0)
        return readFileSync(png)
      }
      const first = render('first'),
        second = render('second')
      if (!first.equals(second)) {
        await info.attach('first.png', {body: first, contentType: 'image/png'})
        await info.attach('second.png', {body: second, contentType: 'image/png'})
      }
      const size = (png: Buffer) => `${png.readUInt32BE(16)}x${png.readUInt32BE(20)}, ${png.length} bytes`
      expect(first.equals(second), `two PNGs of the same comparison differ: ${size(first)} and ${size(second)}`).toBe(true)
    } finally {
      rmSync(repository, {recursive: true, force: true})
    }
  })
}
