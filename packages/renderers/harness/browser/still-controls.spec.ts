import {readFileSync} from 'node:fs'
import {expect, test, type Page} from '@playwright/test'

/**
 * What the probe call `stillControls` (the `still-controls` check) finds in a still image, in a plain document whose
 * own script adds its elements and listeners once the probe is in, as a renderer's does: controls by their markup, and
 * those that only behave as one, a click listener or a pointer cursor of their own.
 */
const origin = 'http://still-controls.test'
const probe = () => readFileSync(new URL('../../testing/dist/probe.js', import.meta.url), 'utf8')

const document = `<!doctype html><html><body><div id="root"></div><script type="module">
  await import('/probe.js')
  const root = document.getElementById('root')
  root.innerHTML = \`
    <button type="button" class="marked">Show all</button>
    <div class="listened">3 unchanged fields <span class="inner">(open)</span></div>
    <span class="pointer" style="cursor: pointer">Sort</span>
    <svg width="40" height="20"><g class="react" data-x=""><rect width="40" height="20"></rect></g></svg>
    <div class="card" data-entity-id="a">A <span class="pointer-inherited">B</span> <span class="part">C</span> <span class="expander" style="cursor: pointer">+</span></div>
    <div class="react-root"></div>
    <div class="holds"><div data-entity-id="b">B</div></div>
    <div class="unseen" style="visibility: hidden">Hidden</div>
    <div class="removed">Removed</div>
    <div class="once">Once</div>
    <div class="aborted">Aborted</div>
    <div class="twice">Twice</div>
    <div class="captured">Captured</div>
    <div class="stopped">Stopped</div>
    <div class="readded">Readded</div>
    <div class="nulled">Nulled</div>
    <div class="react-left">React left</div>
    <div class="pointing" style="cursor: pointer"><div data-entity-id="d">D</div><span class="beside" style="cursor: pointer">More</span></div>
    <svg width="40" height="20"><g role="button" data-entity-id="e" style="cursor: pointer"><rect width="20" height="20"></rect><rect class="expand" x="20" width="20" height="20" style="cursor: pointer"></rect></g></svg>
    <div class="svelte">Svelte</div>
  \`
  const listen = selector => root.querySelector(selector).addEventListener('click', () => {})
  listen('.listened')
  listen('.inner')
  listen('.card')
  listen('.holds')
  listen('.unseen')
  // A part that selects its item, and the empty root React renders into, which it listens on for every handler.
  listen('.part')
  listen('.react-root')
  root.querySelector('.react-root')['_reactListeningtest'] = true
  root.querySelector('.react-root').onclick = () => {}
  const removed = () => {}
  root.querySelector('.removed').addEventListener('click', removed)
  root.querySelector('.removed').removeEventListener('click', removed)
  // Gone as the browser forgets them: a once listener that fired, one whose signal aborted, and one added twice (kept
  // once) then removed. One removed with the other capture flag stays.
  const once = root.querySelector('.once')
  once.addEventListener('click', () => {}, {once: true})
  once.click()
  const abort = new AbortController()
  root.querySelector('.aborted').addEventListener('click', () => {}, {signal: abort.signal})
  abort.abort()
  const twice = () => {}
  root.querySelector('.twice').addEventListener('click', twice)
  root.querySelector('.twice').addEventListener('click', twice)
  root.querySelector('.twice').removeEventListener('click', twice)
  const captured = () => {}
  root.querySelector('.captured').addEventListener('click', captured, true)
  root.querySelector('.captured').removeEventListener('click', captured)
  // A once listener that stops the event is forgotten all the same, and still runs. One removed and added again lives
  // on when the first one's signal aborts. Null options are none.
  const stopped = root.querySelector('.stopped')
  stopped.addEventListener('click', event => {
    event.stopImmediatePropagation()
    window.ranOnce = true
  }, {once: true})
  stopped.click()
  const readded = () => {}
  const first = new AbortController()
  root.querySelector('.readded').addEventListener('click', readded, {signal: first.signal})
  root.querySelector('.readded').removeEventListener('click', readded)
  root.querySelector('.readded').addEventListener('click', readded)
  first.abort()
  root.querySelector('.nulled').addEventListener('click', () => {}, null)
  root.querySelector('.card').style.cursor = 'pointer'
  // React keeps an element's handlers in its props and calls them from the root it listens on.
  root.querySelector('.react')['__reactProps$test'] = {onClick: () => {}}
  // The empty onclick React leaves when an element's onClick goes, which its props no longer have.
  root.querySelector('.react-left')['__reactProps$test'] = {}
  root.querySelector('.react-left').onclick = () => {}
  // Svelte 5 keeps an element's delegated handlers in a map under a symbol described 'events'.
  root.querySelector('.svelte')[Symbol('events')] = {click: () => {}}
  const channel = new MessageChannel()
  channel.port1.onmessage = ({data}) => {
    if (data.id === 1) window.found = data.result
  }
  postMessage({projectionsProbe: 0, type: 'connect'}, '*', [channel.port2])
  channel.port1.postMessage({id: 1, call: 'stillControls'})
</script></body></html>`

declare global {
  var found: string[] | undefined
  var ranOnce: boolean | undefined
}

async function open(target: Page): Promise<string[]> {
  test.skip(test.info().project.name !== 'chromium-desktop', 'The probe in a plain document; one engine runs it.')
  await target.route(`${origin}/**`, route => {
    const {pathname} = new URL(route.request().url())
    if (pathname === '/probe.js') return route.fulfill({contentType: 'text/javascript', body: probe()})
    return route.fulfill({contentType: 'text/html', body: document})
  })
  await target.goto(`${origin}/`)
  await expect.poll(() => target.evaluate(() => globalThis.found)).toBeDefined()
  return (await target.evaluate(() => globalThis.found)) ?? []
}

test('a still finds controls by their markup and by what they do, and passes items, their parts and what holds them', async ({
  page: target,
}) => {
  expect(await open(target)).toEqual([
    'button.marked "Show all"',
    'div.listened "3 unchanged fields (open)" (a click listener)',
    'span.pointer "Sort" (a pointer cursor)',
    'g.react (a click listener)',
    'span.expander "+" (a pointer cursor)',
    'div.captured "Captured" (a click listener)',
    'div.readded "Readded" (a click listener)',
    'div.nulled "Nulled" (a click listener)',
    'span.beside "More" (a pointer cursor)',
    'rect.expand (a pointer cursor)',
    'div.svelte "Svelte" (a click listener)',
  ])
  expect(await target.evaluate(() => globalThis.ranOnce), 'the once listener still ran').toBe(true)
})
