// A reconnecting viewer page's proof check (`viewer/proof.ts`): it sends its token only to a server that proves, with
// the token's HMAC of a fresh challenge, that it holds it.
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {createHash, createHmac, randomBytes} from 'node:crypto'
import {proofOf, serverProves} from '../dist/ui/viewer/proof.js'
import {hmacSha256, sha256} from '../dist/ui/viewer/sha256.js'

// Not hexadecimal, so the random hex challenge in a proof's question can't contain it by chance: a check that the token
// is never sent finds it only where it was sent.
const token = 'token-xyz'
const base = new URL(`http://127.0.0.1:4100/${token}/`)

test("a proof is the token's HMAC of the challenge, as the viewer makes it", async () => {
  // The same token and challenge as the CLI's `a_proof_is_the_tokens_hmac_of_the_challenge`.
  assert.equal(
    await proofOf('ab12', '0123456789abcdef0123456789abcdef'),
    'cd93c26d7535683215295eaeb9b2b69fed1e4244412cc11b8b4ddc94c4dc7b10',
  )
})

test('only a server that proves it holds the token passes, and the token is never sent to ask', async () => {
  const asked = []
  const server = answer => async (url, init) => {
    asked.push({url: String(url), init})
    const challenge = new URL(url).searchParams.get('challenge')
    return new Response(await answer(challenge), {status: 200})
  }
  assert.equal(
    await serverProves(
      base,
      undefined,
      server(challenge => proofOf(token, challenge)),
    ),
    true,
  )
  // Another process at the port: no proof, a proof for another token, or one replayed for another challenge.
  assert.equal(
    await serverProves(
      base,
      undefined,
      server(() => 'not a proof'),
    ),
    false,
  )
  assert.equal(
    await serverProves(
      base,
      undefined,
      server(challenge => proofOf('another-token', challenge)),
    ),
    false,
  )
  assert.equal(
    await serverProves(
      base,
      undefined,
      server(() => proofOf(token, '0'.repeat(32))),
    ),
    false,
  )
  assert.equal(await serverProves(base, undefined, async () => new Response('', {status: 404})), false)
  assert.equal(
    await serverProves(base, undefined, async () => {
      throw new TypeError('refused')
    }),
    false,
  )
  for (const {url, init} of asked) {
    assert.ok(!url.includes(token), url)
    assert.equal(new URL(url).pathname, '/proof')
    assert.equal(init.referrerPolicy, 'no-referrer')
  }
  // Each ask has its own challenge.
  assert.equal(new Set(asked.map(({url}) => new URL(url).searchParams.get('challenge'))).size, asked.length)
})

test('the page hashes as SHA-256 and HMAC-SHA256 do, without WebCrypto, which plain-http frames lack', () => {
  for (const length of [0, 1, 55, 56, 63, 64, 65, 200]) {
    const message = randomBytes(length)
    assert.equal(Buffer.from(sha256(message)).toString('hex'), createHash('sha256').update(message).digest('hex'), `${length} bytes`)
    for (const key of [randomBytes(4), randomBytes(64), randomBytes(131)]) {
      assert.equal(
        Buffer.from(hmacSha256(key, message)).toString('hex'),
        createHmac('sha256', key).update(message).digest('hex'),
        `${length} bytes, a ${key.length}-byte key`,
      )
    }
  }
})

test("a served page's every request to the viewer's origin waits for the proof, and none goes to a server without it", async () => {
  const {guardPageFetch, unprovenMessage} = await import('../dist/ui/viewer/proven-fetch.js')
  const make = proving => {
    const sent = []
    const native = async input => {
      const url = new URL(String(input instanceof Request ? input.url : input), base.href)
      sent.push(url.pathname + url.search)
      if (url.pathname === '/proof') {
        const challenge = url.searchParams.get('challenge')
        return new Response(proving ? proofOf(token, challenge) : 'no', {status: 200})
      }
      return new Response('ok', {status: 200})
    }
    const view = {fetch: native, location: {href: base.href}}
    return {sent, native, view}
  }
  // The viewer: a renderer document under the token is fetched once the server proves it holds it.
  const viewer = make(true)
  const restore = guardPageFetch(base, viewer.native, viewer.view)
  assert.equal(await (await viewer.view.fetch('renderers/graph/index.html')).text(), 'ok')
  assert.deepEqual(
    viewer.sent.map(path => path.split('?')[0]),
    ['/proof', `/${token}/renderers/graph/index.html`],
  )
  // Another origin is not the viewer's: no proof is asked.
  await viewer.view.fetch(new URL('http://localhost:9/x'))
  assert.equal(viewer.sent.at(-1), '/x')
  restore()
  assert.equal(viewer.view.fetch, viewer.native)
  // A process that took the port: nothing with the token is sent, only the proof's question.
  const taken = make(false)
  guardPageFetch(base, taken.native, taken.view)
  await assert.rejects(taken.view.fetch(new Request(new URL('renderers/index.json', base))), {message: unprovenMessage})
  assert.ok(taken.sent.every(path => path.startsWith('/proof?')) && !taken.sent.some(path => path.includes(token)), String(taken.sent))
})
