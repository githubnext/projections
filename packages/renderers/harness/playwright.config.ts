import {fileURLToPath} from 'node:url'
import {defineConfig, devices} from '@playwright/test'
import {chromiumAt} from '@githubnext/projections-renderer-testing/density'
import {webkitWasmAffected, webkitWasmRetries} from '@githubnext/projections-renderer-testing/webkit-wasm'

/**
 * Runs every renderer package's browser suite: `packages/renderers/<package>/browser/*.spec.ts`.
 * Filter by path, for example `npm run test:browser -w @githubnext/projections-renderer-harness -- database/`.
 */
// WebKit on macOS records no trace, even in CI: tracing it holds every context's IOSurfaces in wired memory, which can't be compressed or
// swapped, until the runner's WebKit processes die or stop answering mid-test (githubnext/projections#94).
const webkitTrace = process.platform === 'darwin' ? {trace: 'off' as const} : {}

const ignored = /[\\/]node_modules[\\/]/u
/** The renderer checks timed on large documents (check-performance.spec.ts). */
const performance = /[\\/]harness[\\/]browser[\\/]check-performance\.spec\.ts$/u

export default defineConfig({
  testDir: '..',
  testMatch: /[\\/]browser[\\/][^\\/]+\.spec\.ts$/u,
  testIgnore: ignored,
  fullyParallel: true,
  // CI runners have few cores (two for private repositories); more workers than cores starve Linux WebKit.
  workers: process.env.CI ? '100%' : 4,
  globalSetup: './playwright/setup.ts',
  // Linux WebKit on CI runners is several times slower than a workstation, and these tests loop over every scenario of
  // a renderer (a graph scenario takes up to 13 s to load there): they get four times the time there.
  timeout: process.env.CI ? 120_000 : 30_000,
  expect: {timeout: process.env.CI ? 30_000 : 10_000},
  // Traces only in CI: on macOS each traced WebKit run leaks about 2 GB of IOSurfaces into the kernel until reboot.
  // Locally, pass `--trace on` to one Chromium run when you need a trace.
  use: {screenshot: 'only-on-failure', trace: process.env.CI ? 'retain-on-failure' : 'off'},
  reporter: [
    [process.env.CI ? 'dot' : 'list'],
    // By path: Playwright resolves a reporter with require.resolve, and the package exports it for import alone.
    ...(webkitWasmAffected
      ? [[fileURLToPath(import.meta.resolve('@githubnext/projections-renderer-testing/webkit-wasm'))] as [string]]
      : []),
    // Each test's duration, for dealing CI's shards by time, when BROWSER_TIMINGS names the file (the browser action).
    ...(process.env.BROWSER_TIMINGS ? [[fileURLToPath(new URL('playwright/timings.ts', import.meta.url))] as [string]] : []),
  ],
  outputDir: './test-results',
  projects: [
    {name: 'chromium-desktop', testIgnore: [ignored, performance], use: chromiumAt(devices['Desktop Chrome'])},
    // WebKit on Apple silicon retries a failed test once, for its Wasm tier-up bug (webkit-wasm in the testing package).
    {
      name: 'webkit-desktop',
      testIgnore: [ignored, performance],
      retries: webkitWasmRetries,
      use: {...devices['Desktop Safari'], ...webkitTrace},
    },
    {name: 'chromium-mobile', testIgnore: [ignored, performance], use: chromiumAt(devices['Pixel 7'])},
    {name: 'webkit-mobile', testIgnore: [ignored, performance], retries: webkitWasmRetries, use: {...devices['iPhone 13'], ...webkitTrace}},
    // The timed checks, alone: CI gives them a job of their own, so no other test competes for the runner's cores while
    // they're timed. Run them alone locally too: npm run test:browser -- --project=performance.
    {name: 'performance', testMatch: performance, use: chromiumAt(devices['Desktop Chrome'])},
  ],
})
