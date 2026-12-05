import {expect} from '@playwright/test'

/**
 * What `read` returns once two readings `interval` ms apart agree (and `ready`
 * holds of them): resizes, refits and moves have settled. Fails if they never
 * do within the expectation's timeout.
 */
export async function settled<T>(
  read: () => Promise<T>,
  {interval = 250, ready = () => true}: {interval?: number; ready?: (reading: T) => boolean} = {},
): Promise<T> {
  let previous: string | undefined
  let reading!: T
  await expect
    .poll(
      async () => {
        reading = await read()
        const key = JSON.stringify(reading)
        const same = key === previous && ready(reading)
        previous = key
        return same
      },
      {message: 'readings settle', intervals: [interval]},
    )
    .toBe(true)
  return reading
}
