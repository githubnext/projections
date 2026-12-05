import {expect} from '@playwright/test'

/**
 * What `read` returns once two readings 250ms apart agree: resizes and refits
 * have settled. Fails if they never do within the expectation's timeout.
 */
export async function settled<T>(read: () => Promise<T>): Promise<T> {
  let previous: string | undefined
  let reading!: T
  await expect
    .poll(
      async () => {
        reading = await read()
        const key = JSON.stringify(reading)
        const same = key === previous
        previous = key
        return same
      },
      {message: 'readings settle', intervals: [250]},
    )
    .toBe(true)
  return reading
}
