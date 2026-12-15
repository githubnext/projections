import {expect, test} from '@playwright/test'
import type {EntitySample} from '@githubnext/projections-renderer-testing/playwright'
import {fileURLToPath} from 'node:url'

const probeScript = fileURLToPath(new URL('../../testing/dist/probe.js', import.meta.url))

test('striping ignores the neutral row surface but keeps other fills in the paint comparison', async ({page}) => {
  await page.setContent(`
    <style>
      body {
        --projections-color-surface-raised: #fff;
        --projections-color-bg-subtle: rgb(240, 241, 242);
      }
      body[data-dark] {
        --projections-color-surface-raised: #222;
        --projections-color-bg-subtle: color-mix(in srgb, #222 50%, #444);
      }
      .raised, .raised span { background-color: var(--projections-color-surface-raised) }
      .stripe, .stripe span { background-color: var(--projections-color-bg-subtle) }
      .changed, .changed span, .changed-cell span { background-color: rgb(190, 40, 60) }
      .changed-cell { background-color: var(--projections-color-surface-raised) }
    </style>
    <div data-entity-id="raised" data-projections-stripe class="raised"><span>Row</span></div>
    <div data-entity-id="stripe" data-projections-stripe class="stripe"><span>Row</span></div>
    <div data-entity-id="changed" data-projections-stripe class="changed"><span>Row</span></div>
    <div data-entity-id="changed-cell" data-projections-stripe class="changed-cell"><span>Row</span></div>
    <div data-entity-id="transparent" data-projections-stripe>Declaration</div>
    <div data-entity-id="striped-declaration" data-projections-stripe style="background:var(--projections-color-bg-subtle)">Declaration</div>
  `)
  await page.addScriptTag({path: probeScript})
  for (const dark of [false, true]) {
    const samples = await page.evaluate(
      darkMode =>
        new Promise<EntitySample[]>((resolve, reject) => {
          document.body.toggleAttribute('data-dark', darkMode)
          const channel = new MessageChannel()
          channel.port1.addEventListener(
            'message',
            ({data: reply}: MessageEvent<{id: number; result?: EntitySample[]; error?: string}>) => {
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
      dark,
    )
    const byKey = new Map(samples.map(sample => [sample.key, sample]))
    expect(samples).toHaveLength(6)
    const raised = byKey.get('raised')
    const stripe = byKey.get('stripe')
    expect(raised?.paint).not.toBe(stripe?.paint)
    expect(raised?.across?.paint).toBeDefined()
    expect(raised?.across?.paint).toBe(stripe?.across?.paint)
    expect(raised?.across?.paint).not.toBe(byKey.get('changed')?.across?.paint)
    expect(raised?.across?.paint).not.toBe(byKey.get('changed-cell')?.across?.paint)
    expect(byKey.get('transparent')?.across?.paint).toBe(byKey.get('striped-declaration')?.across?.paint)
  }
})
