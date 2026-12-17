import {expect, test} from '@playwright/test'
import type {EntitySample} from '@githubnext/projections-renderer-testing/playwright'
import {fileURLToPath} from 'node:url'

const probeScript = fileURLToPath(new URL('../../testing/dist/probe.js', import.meta.url))

/** A boundary whose heading is drawn in a layer over its relationships, its copy in the boundary unseen, as the kit does. */
const boundary = (id: string, heading: string, halo: string) => `
  <g data-entity-id="${id}">
    <rect width="200" height="80" fill="none" stroke="gray"></rect>
    <g style="opacity: 0"><text x="16" y="28" fill="black">Package ${id}</text></g>
  </g>
  <g data-label-of="${id}">
    <g class="pk-group-halo"><text x="16" y="28" fill="${halo}" stroke="${halo}" stroke-width="6">Package ${id}</text></g>
    <text x="16" y="28" fill="${heading}">Package ${id}</text>
  </g>`

test("an entity's samples read the heading drawn apart from it, and not its halo", async ({page}) => {
  await page.setContent(`
    <svg width="800" height="400">
      <g transform="translate(0 0)">${boundary('a', 'black', 'white')}</g>
      <g transform="translate(0 100)">${boundary('b', 'rgb(190, 40, 60)', 'white')}</g>
      <g transform="translate(0 200)">${boundary('c', 'black', 'rgb(200, 240, 200)')}</g>
    </svg>
  `)
  await page.addScriptTag({path: probeScript})
  const samples = await page.evaluate(
    () =>
      new Promise<EntitySample[]>((resolve, reject) => {
        const channel = new MessageChannel()
        channel.port1.addEventListener(
          'message',
          ({
            data: reply,
          }: MessageEvent<{
            id: number
            result?: EntitySample[]
            error?: string
          }>) => {
            if (reply.id === 0) {
              channel.port1.postMessage({id: 1, call: 'samples'})
              return
            }
            channel.port1.close()
            if (reply.result === undefined) reject(new Error(reply.error ?? 'The probe returned no samples'))
            else resolve(reply.result)
          },
        )
        channel.port1.start()
        window.postMessage({projectionsProbe: 0, type: 'connect'}, '*', [channel.port2])
      }),
  )
  const byId = new Map(samples.map(sample => [sample.id, sample]))
  // The heading's words are the boundary's text, read once: its unseen copy and its halo aren't.
  expect(byId.get('a')?.text).toBe('Package a')
  // A heading painted otherwise (a change mark left at an endpoint) is the boundary's paint; a halo painted otherwise isn't.
  expect(byId.get('b')?.paint).not.toBe(byId.get('a')?.paint)
  expect(byId.get('c')?.paint).toBe(byId.get('a')?.paint)
})
