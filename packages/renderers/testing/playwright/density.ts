import type {
  Fixtures,
  LaunchOptions,
  PlaywrightTestArgs,
  PlaywrightTestOptions,
  PlaywrightWorkerArgs,
  PlaywrightWorkerOptions,
} from '@playwright/test'

/**
 * Chromium 159 and later lay out an out-of-process frame at its size times the browser's own density divided by the
 * density a page emulates (`deviceScaleFactor`): at 2× in a browser that draws at 1×, as headless Chromium does, a
 * sandboxed renderer frame Chromium runs in a process of its own lays itself out at half its width and draws only its
 * left half (microsoft/playwright#44446). A real display, or a browser launched at the density its pages emulate, lays
 * it out at its size. So every Chromium launch here is at the density its pages emulate: `chromiumAt` for a project's
 * device and `atDensity` for a test file at another density. WebKit has neither the switch nor the bug.
 */
const densitySwitch = '--force-device-scale-factor='

/** `args` that launch Chromium at `scale` device pixels per CSS pixel, in place of any density they already set. */
export function densityArgs(args: readonly string[] | undefined, scale: number): string[] {
  return [...(args ?? []).filter(arg => !arg.startsWith(densitySwitch)), `${densitySwitch}${scale}`]
}

/** A Chromium project's `use`: `device`, with the browser launched at the device's density (and `launchOptions`). */
export function chromiumAt<Device extends {deviceScaleFactor: number}>(device: Device, launchOptions: LaunchOptions = {}) {
  return {...device, launchOptions: {...launchOptions, args: densityArgs(launchOptions.args, device.deviceScaleFactor)}}
}

type Use = Fixtures<object, object, PlaywrightTestArgs & PlaywrightTestOptions, PlaywrightWorkerArgs & PlaywrightWorkerOptions>

/**
 * A test file's `test.use` for pages at `scale` device pixels per CSS pixel, in a Chromium launched at that density too
 * (its project's `launchOptions` otherwise kept). Only at a file's top level: the launch runs its tests in a worker of
 * their own, which Playwright doesn't start for a `describe`. A file at two densities is two files.
 */
export function atDensity(scale: number): Use {
  return {
    deviceScaleFactor: scale,
    launchOptions: [
      async ({browserName, launchOptions}, use) => {
        if (browserName === 'chromium') await use({...launchOptions, args: densityArgs(launchOptions.args, scale)})
        else await use(launchOptions)
      },
      {scope: 'worker'},
    ],
  }
}
