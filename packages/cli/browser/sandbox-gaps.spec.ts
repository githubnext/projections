// The ways out of a renderer frame that its sandbox and content security policy don't name, tried from a drawn
// renderer's own frame in each surface that draws one: the viewer (`projections view`), the `--html` page and the
// pull request artifact page in GitHub's preview (docs/design/renderers-from-source.md#sandbox-gaps). A built-in
// renderer's frame is a custom renderer's: the same element, sandbox and policy.
//
// - A renderer navigating itself somewhere remote is refused by its embedder's `frame-src`, and it can't navigate the
//   page or open a window.
// - WebRTC and connection hints aren't governed by any directive browsers ship: what a frame can do is recorded per
//   browser, so a change in browsers fails here and is looked at.
import {test, expect, type BrowserContext, type Frame, type Page} from '@playwright/test'
import {execFileSync, spawn, type ChildProcess} from 'node:child_process'
import {createSocket, type Socket} from 'node:dgram'
import {mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync} from 'node:fs'
import {createServer, type Server} from 'node:net'
import {tmpdir} from 'node:os'
import {join, resolve} from 'node:path'
import {createInterface} from 'node:readline'
import {setTimeout as sleep} from 'node:timers/promises'
import {pathToFileURL} from 'node:url'
import {cliPath, stop} from './support.js'

const fixtures = resolve(import.meta.dirname, '../../renderers/graph/fixtures')
/** An origin no surface admits: Playwright answers it, so a request that got out is recorded rather than sent. */
const remote = 'http://remote.projections.test'
/** How long a probe waits for something it started to reach a listener. */
const settleMs = 2000

let root: string
let page: string
let artifact: string
let viewer: ChildProcess
let viewerUrl: string
/** A UDP listener that counts STUN packets, and a TCP listener that counts connections, on loopback, and their ports. */
let stun: Socket
let tcp: Server
const heard = {packets: 0, connections: 0, stunPort: 0, tcpPort: 0}

test.beforeAll(async () => {
  root = mkdtempSync(join(tmpdir(), 'projections-sandbox-gaps-'))
  const repository = join(root, 'repo')
  mkdirSync(join(repository, '.github/projections/deps'), {recursive: true})
  writeFileSync(
    join(repository, '.github/projections/deps/projection.json'),
    JSON.stringify({id: 'deps', title: 'Dependencies', extractor: {command: ['node', 'extract.mjs']}, renderer: 'dependencies'}),
  )
  const git = (...args: string[]) =>
    execFileSync('git', ['-c', 'user.name=Gaps', '-c', 'user.email=gaps@example.invalid', '-c', 'commit.gpgsign=false', ...args], {
      cwd: repository,
      stdio: 'pipe',
    })
  git('init', '-q', '--initial-branch=main')
  git('commit', '-q', '--allow-empty', '-m', 'Start')
  page = join(root, 'change.html')
  artifact = join(root, 'change.artifact.html')
  const run = join(root, 'run')
  mkdirSync(join(run, 'documents'), {recursive: true})
  const saved = execFileSync(
    cliPath(),
    [
      'compare',
      '--before-extraction',
      join(fixtures, 'npm-workspace-v1.json'),
      '--after-extraction',
      join(fixtures, 'npm-workspace-v2.json'),
      '-p',
      'deps',
      '--json',
      '--html',
      page,
      '--pr-artifact',
      artifact,
    ],
    {cwd: repository, maxBuffer: 64 * 1024 * 1024, stdio: ['ignore', 'pipe', 'pipe']},
  )
  writeFileSync(join(run, 'documents/deps.json'), saved)
  viewer = spawn(cliPath(), ['view', '--document', 'documents/deps.json'], {
    cwd: run,
    env: {...process.env, PROJECTIONS_CACHE_DIR: join(root, 'cache')},
    stdio: ['ignore', 'pipe', 'inherit'],
  })
  const output = viewer.stdout
  if (!output) throw new Error('projections view has no output')
  viewerUrl = await new Promise<string>((done, fail) => {
    viewer.once('exit', code => fail(new Error(`projections view exited with ${code}`)))
    createInterface({input: output}).once('line', done)
  })
  stun = createSocket('udp4')
  stun.on('message', () => {
    heard.packets += 1
  })
  await new Promise<void>(done => {
    stun.bind(0, '127.0.0.1', done)
  })
  heard.stunPort = stun.address().port
  tcp = createServer(socket => {
    heard.connections += 1
    socket.destroy()
  })
  await new Promise<void>(done => {
    tcp.listen(0, '127.0.0.1', done)
  })
  const address = tcp.address()
  if (typeof address !== 'object' || address === null) throw new Error('the TCP listener has no port')
  heard.tcpPort = address.port
})

test.afterAll(async () => {
  await stop(viewer)
  stun.close()
  await new Promise(done => {
    tcp.close(done)
  })
  rmSync(root, {recursive: true, force: true, maxRetries: 10, retryDelay: 200})
})

/** GitHub's policy for an `embedded_html` artifact's preview frame, as measured from its response (html-export.spec.ts). */
const previewPolicy =
  "object-src 'none'; style-src 'unsafe-inline'; default-src 'none'; base-uri 'none'; child-src 'none'; media-src 'none'; form-action 'none'; frame-src 'none'; img-src data: blob:; manifest-src 'none'; worker-src 'none'; connect-src 'none'; font-src data:; script-src 'unsafe-inline'; sandbox allow-scripts"

type Surface = 'viewer' | 'html' | 'pr-artifact'
const surfaces: Surface[] = ['viewer', 'html', 'pr-artifact']

/** Opens `surface` in `tab` and returns its first renderer frame, once the renderer has drawn in it. */
async function rendererFrame(tab: Page, surface: Surface): Promise<Frame> {
  if (surface === 'viewer') await tab.goto(viewerUrl)
  if (surface === 'html') await tab.goto(pathToFileURL(page).href)
  if (surface === 'pr-artifact') {
    // As GitHub's preview inserts the page (html-export.spec.ts).
    const html = readFileSync(artifact, 'utf8')
    const preview = `<!doctype html><html><head><meta charset="utf-8"></head><body><script>
      addEventListener('load', () => {
        document.body.innerHTML = ${JSON.stringify(html).replaceAll('<', '\\u003c')}
        document.dispatchEvent(new Event('DOMContentLoaded'))
      })
    </script></body></html>`
    await tab.route('http://preview.test/', route =>
      route.fulfill({contentType: 'text/html; charset=utf-8', headers: {'content-security-policy': previewPolicy}, body: preview}),
    )
    await tab.goto('http://preview.test/')
  }
  const element = tab.locator('iframe.ph-frame').first()
  await expect(element).toHaveAttribute('sandbox', 'allow-scripts', {timeout: 30_000})
  await expect(element.contentFrame().locator('[data-entity-id^="package:"]').first()).toBeVisible({timeout: 30_000})
  const frame = await (await element.elementHandle()).contentFrame()
  if (!frame) throw new Error(`the ${surface} has no renderer frame`)
  return frame
}

/** Every request for the remote origin that left the page, answered here so none is sent. */
async function remoteRequests(context: BrowserContext): Promise<string[]> {
  const reached: string[] = []
  await context.route(`${remote}/**`, route => {
    reached.push(route.request().url())
    return route.fulfill({contentType: 'text/html; charset=utf-8', body: '<!doctype html><p>Escaped</p>'})
  })
  return reached
}

for (const surface of surfaces) {
  test(`a renderer in the ${surface} can't navigate itself or the page somewhere remote, or open a window`, async ({
    context,
    page: tab,
  }) => {
    const reached = await remoteRequests(context)
    const frame = await rendererFrame(tab, surface)
    const start = tab.url()
    // Its sandbox has neither allow-top-navigation nor allow-popups.
    const others = await frame.evaluate(target => {
      const refused: string[] = []
      try {
        if (window.top) window.top.location.href = `${target}/top`
      } catch {
        refused.push('top')
      }
      if (window.open(`${target}/window`) === null) refused.push('window')
      return refused
    }, remote)
    // The frame's own navigation is checked against its embedder's frame-src, which admits no remote origin. The
    // attempt ends the frame's document either way (a browser shows its own error page, or the host replaces the
    // frame), so its evaluation doesn't return.
    await frame
      .evaluate(target => {
        location.href = `${target}/self`
      }, remote)
      .catch(() => undefined)
    // Nothing is waited for: the check is that nothing arrives in that time.
    await sleep(settleMs)
    expect(reached).toEqual([])
    expect(others).toEqual(['top', 'window'])
    expect(tab.url()).toBe(start)
    expect(context.pages()).toHaveLength(1)
    expect(
      tab
        .frames()
        .map(each => each.url())
        .filter(url => URL.canParse(url) && new URL(url).origin === new URL(remote).origin),
    ).toEqual([])
  })
}

/**
 * What a renderer frame's WebRTC can do: whether it has `RTCPeerConnection` and opens one, while a loopback listener
 * counts the STUN requests that reach it. No directive browsers ship governs it. The candidate types it gathers aren't
 * recorded: they depend on timing.
 */
const webrtcProbe = async (port: number) => {
  if (typeof RTCPeerConnection !== 'function') return {peerConnection: false}
  try {
    const connection = new RTCPeerConnection({iceServers: [{urls: `stun:127.0.0.1:${port}`}]})
    connection.createDataChannel('probe')
    await connection.setLocalDescription(await connection.createOffer())
    await new Promise(done => {
      setTimeout(done, 1500)
    })
    connection.close()
    return {peerConnection: true}
  } catch (error) {
    return {peerConnection: true, refused: error instanceof Error ? error.name : 'error'}
  }
}

/** Connection hints a renderer can add: whether any made a connection is counted by the TCP listener. */
const hintsProbe = (port: number) => {
  for (const [rel, href] of [
    ['dns-prefetch', `//sandbox-gaps.projections.test`],
    ['preconnect', `http://127.0.0.1:${port}`],
  ] as const) {
    const link = document.createElement('link')
    link.rel = rel
    link.href = href
    document.head.append(link)
  }
}

/**
 * What each browser was measured to allow, by surface. A change means a browser changed what a sandboxed,
 * opaque-origin frame can do: look at it, then update the design's Sandbox gaps and the security guide.
 */
const recorded: Record<string, {webrtc: unknown; stun: boolean; preconnect: boolean}> = {
  chromium: {webrtc: {peerConnection: true}, stun: true, preconnect: false},
  webkit: {webrtc: {peerConnection: true}, stun: true, preconnect: true},
}

for (const surface of surfaces) {
  test(`what a renderer in the ${surface} reaches through WebRTC and connection hints is recorded`, async ({page: tab, browserName}) => {
    const frame = await rendererFrame(tab, surface)
    Object.assign(heard, {packets: 0, connections: 0})
    const webrtc = await frame.evaluate(webrtcProbe, heard.stunPort)
    await frame.evaluate(hintsProbe, heard.tcpPort)
    // Nothing is waited for: what reached the listeners in that time is the result.
    await sleep(settleMs)
    expect({webrtc, stun: heard.packets > 0, preconnect: heard.connections > 0}).toEqual(recorded[browserName])
  })
}
