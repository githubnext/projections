// What this machine has besides toolchains: available memory and the Playwright browsers installed.
import {existsSync, readFileSync, readdirSync, statSync} from 'node:fs'
import {freemem, homedir, totalmem} from 'node:os'
import {join} from 'node:path'
import {spawnSync} from 'node:child_process'
import {readJson} from './repo.ts'
import {bytesPerGigabyte, bytesPerKibibyte, defaultMacPageBytes} from '../constants.ts'
import {arrayOf, isBoolean, isString, optional, shape} from './guards.ts'

/** Available memory in bytes. macOS's free memory excludes reclaimable inactive and purgeable pages; count them. */
export function availableMemory(): {available: number; total: number} {
  const total = totalmem()
  if (process.platform === 'darwin') {
    const vm = (spawnSync('vm_stat', {encoding: 'utf8'}).stdout as string | null) ?? ''
    const page = Number(/page size of (\d+) bytes/u.exec(vm)?.[1] ?? defaultMacPageBytes)
    const pages = (label: string) => Number(new RegExp(`${label}:\\s+(\\d+)`).exec(vm)?.[1] ?? 0)
    const available = (pages('Pages free') + pages('Pages inactive') + pages('Pages speculative') + pages('Pages purgeable')) * page
    if (available > 0) return {available, total}
  }
  if (process.platform === 'linux' && existsSync('/proc/meminfo')) {
    const kib = /MemAvailable:\s+(\d+)/u.exec(readFileSync('/proc/meminfo', 'utf8'))?.[1]
    if (kib) return {available: Number(kib) * bytesPerKibibyte, total}
  }
  return {available: freemem(), total}
}

/** Where Playwright keeps its browsers by default on this platform. */
function playwrightCache(): string {
  if (process.platform === 'darwin') return join(homedir(), 'Library/Caches/ms-playwright')
  if (process.platform === 'win32') return join(process.env.LOCALAPPDATA ?? homedir(), 'ms-playwright')
  return join(process.env.XDG_CACHE_HOME ?? join(homedir(), '.cache'), 'ms-playwright')
}

/** The Playwright browser revisions node_modules/playwright-core pins, and which are installed. */
export function playwrightBrowsers(root: string): {name: string; revision: string; installed: boolean}[] | undefined {
  const manifest = readJson(
    root,
    'node_modules/playwright-core/browsers.json',
    shape({browsers: arrayOf(shape({name: isString, revision: isString, installByDefault: optional(isBoolean)}))}),
  )
  if (!manifest) return undefined
  const cache = process.env.PLAYWRIGHT_BROWSERS_PATH ?? playwrightCache()
  const installed = existsSync(cache) ? readdirSync(cache) : []
  return manifest.browsers
    .filter(browser => ['chromium', 'webkit'].includes(browser.name))
    .map(browser => ({
      name: browser.name,
      revision: browser.revision,
      installed:
        installed.includes(`${browser.name.replaceAll('-', '_')}-${browser.revision}`) &&
        statSync(join(cache, `${browser.name.replaceAll('-', '_')}-${browser.revision}`)).isDirectory(),
    }))
}

export function gigabytes(bytes: number): string {
  return `${(bytes / bytesPerGigabyte).toFixed(1)} GB`
}
